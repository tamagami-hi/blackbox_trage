use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::{
    Router,
    extract::{DefaultBodyLimit, RawQuery, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use futures_util::stream::{self, Stream};
use serde::Serialize;
use tokio::sync::watch;
use tokio::time::Instant;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::control::Switch;
use crate::dhan_api::dhan_oauth::callback::{self, Delivery};
use crate::execution::postback;
use crate::pipeline::Stage;
use crate::server::state::{
    EngineState, EventKind, FEED_SILENCE_LIMIT_MS, LoginDrive, PROFILE, Phase, PostbackOutcome,
    Snapshot, now_millis,
};
use crate::storage::activity;
use crate::telegram::{Severity, notify};

const DEFAULT_ADDR: &str = "0.0.0.0:8081";
const ADDR_VARIABLE: &str = "BLACKBOX_HTTP_ADDR";
const CONSOLE_ROOT: &str = "ui/dist";
const PUBLISH_INTERVAL_VARIABLE: &str = "BLACKBOX_PUBLISH_INTERVAL_MS";
const DEFAULT_PUBLISH_INTERVAL_MS: u64 = 250;
const HEARTBEAT: Duration = Duration::from_secs(1);

pub(crate) fn listen_addr() -> Result<SocketAddr> {
    let raw = std::env::var(ADDR_VARIABLE).unwrap_or_else(|_| DEFAULT_ADDR.to_owned());
    raw.parse()
        .with_context(|| format!("{ADDR_VARIABLE} is not a valid socket address: {raw}"))
}

pub(crate) fn console_root() -> PathBuf {
    crate::config::data_path(CONSOLE_ROOT)
}

pub(crate) fn publish_interval() -> Duration {
    let millis = std::env::var(PUBLISH_INTERVAL_VARIABLE)
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .filter(|millis| *millis > 0)
        .unwrap_or(DEFAULT_PUBLISH_INTERVAL_MS);
    Duration::from_millis(millis)
}

pub(crate) async fn serve(state: EngineState, addr: SocketAddr) -> Result<()> {
    let mut api = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/robots.txt", get(robots))
        .route("/api/state", get(api_state))
        .route("/api/stream", get(api_stream))
        .route("/api/dhan/login", post(api_dhan_login))
        .route("/api/dhan/login/automated", post(api_dhan_login_automated))
        .route("/api/dhan/login/cached", post(api_dhan_login_cached))
        .route("/api/control/{switch}", post(api_control))
        .route("/api/profiles", get(api_profiles))
        .route(
            "/api/profiles/{name}",
            get(api_profile_latest).post(api_profile_save),
        )
        .route("/api/profiles/{name}/apply", post(api_profile_apply))
        .route("/api/activity", get(api_activity))
        .route("/api/execution/{intent}/unwind", post(api_execution_unwind));

    match callback::callback_path() {
        Ok(path) => {
            println!("Serving the Dhan callback at {path}");
            api = api.route(&path, get(dhan_callback));
        }
        Err(error) => println!("Dhan callback route not served: {error:#}"),
    }

    let postback_route =
        callback::postback_path().unwrap_or_else(|_| postback::DEFAULT_POSTBACK_PATH.to_owned());
    println!("Serving Dhan order postbacks at {postback_route}");
    api = api.route(
        &postback_route,
        post(dhan_postback).layer(DefaultBodyLimit::max(postback::MAX_POSTBACK_BYTES * 2)),
    );

    let api = api.with_state(state);

    let root = console_root();
    let app = if root.is_dir() {
        println!("Serving the console from {}", root.display());
        let index = root.join("index.html");
        api.fallback_service(ServeDir::new(&root).fallback(ServeFile::new(index)))
    } else {
        println!(
            "No console build at {}; serving the API only (cd ui && npm ci && npm run build)",
            root.display()
        );
        api
    };

    let app = app.layer(SetResponseHeaderLayer::overriding(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow, noarchive, nosnippet"),
    ));

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("cannot bind the HTTP server to {addr}"))?;

    println!("HTTP server listening on {addr}");

    axum::serve(listener, app)
        .await
        .context("HTTP server failed")
}

fn json(status: StatusCode, body: String) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

fn encoded(status: StatusCode, value: &impl Serialize) -> Response {
    match serde_json::to_string(value) {
        Ok(body) => json(status, body),
        Err(error) => json(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("{{\"error\":\"cannot encode response: {error}\"}}"),
        ),
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Liveness {
    pub(crate) alive: bool,
    pub(crate) version: &'static str,
    pub(crate) profile: &'static str,
    pub(crate) phase: &'static str,
    pub(crate) uptime_seconds: i64,
}

#[derive(Debug, Serialize)]
pub(crate) struct Readiness {
    pub(crate) ready: bool,
    pub(crate) phase: &'static str,
    pub(crate) detail: String,
    pub(crate) reasons: Vec<&'static str>,
    pub(crate) catalog_loaded: bool,
    pub(crate) instruments: usize,
    pub(crate) feed_connected: bool,
    pub(crate) feed_age_ms: Option<u64>,
}

pub(crate) fn liveness(snapshot: &Snapshot) -> Liveness {
    Liveness {
        alive: true,
        version: snapshot.version,
        profile: PROFILE,
        phase: snapshot.phase_label,
        uptime_seconds: snapshot.uptime_seconds,
    }
}

pub(crate) fn readiness(snapshot: &Snapshot, now: i64) -> Readiness {
    let mut reasons = Vec::new();

    if snapshot.phase == Phase::Halted {
        reasons.push("the kill switch is engaged");
    }
    if snapshot.phase == Phase::AuthFailed {
        reasons.push("the broker rejected authentication");
    }
    if snapshot.phase == Phase::InstrumentsFailed {
        reasons.push("the instrument universe could not be built");
    }
    if snapshot.login.pending {
        reasons.push("a Dhan login is in progress");
    }
    if snapshot.login.waiting_for_window.is_some() {
        reasons.push("waiting for the next automatic Dhan login window");
    }
    if !snapshot.phase.is_healthy() {
        reasons.push("the engine is not in a ready phase");
    }
    if snapshot.catalog.is_none() {
        reasons.push("no instrument universe is loaded");
    }
    if !snapshot.feed.connected {
        reasons.push("the market feed is not connected");
    }

    Readiness {
        ready: reasons.is_empty(),
        phase: snapshot.phase_label,
        detail: snapshot.detail.clone(),
        reasons,
        catalog_loaded: snapshot.catalog.is_some(),
        instruments: snapshot.feed.subscribed,
        feed_connected: snapshot.feed.connected,
        feed_age_ms: snapshot.feed_age_ms(now),
    }
}

const ROBOTS: &str = "User-agent: *\nDisallow: /\n";

const AI_CRAWLERS: &[&str] = &[
    "GPTBot",
    "ClaudeBot",
    "Claude-Web",
    "Google-Extended",
    "CCBot",
    "PerplexityBot",
    "Bytespider",
    "Amazonbot",
    "meta-externalagent",
    "Applebot-Extended",
];

pub(crate) fn robots_body() -> String {
    let mut body = String::new();
    for agent in AI_CRAWLERS {
        body.push_str(&format!("User-agent: {agent}\nDisallow: /\n\n"));
    }
    body.push_str(ROBOTS);
    body
}

async fn robots() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        robots_body(),
    )
        .into_response()
}

fn browser_page(status: StatusCode, message: &'static str) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        message,
    )
        .into_response()
}

async fn dhan_callback(RawQuery(query): RawQuery) -> Response {
    match callback::deliver(&query.unwrap_or_default()) {
        Delivery::Accepted => browser_page(
            StatusCode::OK,
            "Dhan login received. You can close this tab.",
        ),
        Delivery::NoLoginPending => browser_page(
            StatusCode::CONFLICT,
            "No Dhan login is in progress. Start one from the console and try again.",
        ),
        Delivery::Invalid => browser_page(
            StatusCode::BAD_REQUEST,
            "Invalid Dhan callback. Finish login in the original browser tab.",
        ),
        Delivery::TooManyAttempts => browser_page(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many callback attempts for this login.",
        ),
    }
}

async fn api_dhan_login(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Manual)
}

async fn api_dhan_login_automated(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Automated)
}

async fn api_dhan_login_cached(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Cached)
}

fn refused(state: &EngineState, detail: &str) -> Response {
    state.stage_blocked(Stage::AutoLogin, detail);
    state.note(EventKind::Login, format!("login request refused: {detail}"));
    encoded(
        StatusCode::CONFLICT,
        &serde_json::json!({ "requested": false, "detail": detail }),
    )
}

fn start_login(state: &EngineState, drive: LoginDrive) -> Response {
    let snapshot = state.snapshot();
    if snapshot.login.pending {
        return encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({
                "requested": false,
                "detail": "a Dhan login is already in progress",
            }),
        );
    }

    if drive == LoginDrive::Automated {
        if state.switch_value(Switch::LiveTrading) {
            return refused(
                state,
                "live trading is on; re-authenticating now could invalidate the token the live \
                 session is trading on. Use the kill switch first if this is deliberate.",
            );
        }
        if !snapshot.login.browser_configured {
            return refused(
                state,
                "DHAN_BROWSER_URL is not set, so there is no sidecar to drive the consent page",
            );
        }
    }

    if drive == LoginDrive::Cached && snapshot.login.cached_session.is_none() {
        return refused(
            state,
            "no cached Dhan session is on disk, or it has expired; there is nothing to start from",
        );
    }

    state.request_login(drive);
    encoded(
        StatusCode::ACCEPTED,
        &serde_json::json!({
            "requested": true,
            "detail": match drive {
                LoginDrive::Automated =>
                    "the sidecar will drive the consent page now, ignoring the login window and \
                     the automated login switch; watch the pipeline for auto login",
                LoginDrive::Cached =>
                    "the engine will start the flow from the cached access token without a new \
                     login, so no consent is spent",
                _ =>
                    "the engine will discard any saved session and start a fresh Dhan login; the \
                     URL appears in login.consent_url within a few seconds",
            },
        }),
    )
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key && !value.is_empty()).then(|| value.to_owned())
    })
}

async fn api_activity(RawQuery(query): RawQuery) -> Response {
    let root = activity::root();
    let days = activity::days(&root);
    match query_value(&query.unwrap_or_default(), "day") {
        None => encoded(
            StatusCode::OK,
            &serde_json::json!({
                "days": days,
                "retention_days": activity::RETENTION_DAYS,
            }),
        ),
        Some(day) => match activity::read(&root, &day) {
            Ok(records) => encoded(
                StatusCode::OK,
                &serde_json::json!({
                    "days": days,
                    "retention_days": activity::RETENTION_DAYS,
                    "day": day,
                    "records": records,
                }),
            ),
            Err(error) => encoded(
                StatusCode::BAD_REQUEST,
                &serde_json::json!({ "detail": format!("{error:#}") }),
            ),
        },
    }
}

#[derive(serde::Deserialize)]
struct ControlRequest {
    value: bool,
}

#[derive(serde::Deserialize)]
struct ApplyRequest {
    revision: u64,
    #[serde(default)]
    expected_active_revision: Option<u64>,
}

async fn api_profiles(State(state): State<EngineState>) -> Response {
    let listed = state.profile_catalogue();
    encoded(StatusCode::OK, &serde_json::json!({ "profiles": listed }))
}

async fn api_profile_latest(
    State(state): State<EngineState>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Response {
    match state.profile_saved(&name) {
        Some(profile) => encoded(
            StatusCode::OK,
            &serde_json::json!({ "name": name, "profile": profile }),
        ),
        None => encoded(
            StatusCode::NOT_FOUND,
            &serde_json::json!({ "detail": format!("no saved revision for {name}") }),
        ),
    }
}

async fn api_profile_save(
    State(state): State<EngineState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    body: String,
) -> Response {
    let profile: crate::control::profiles::Profile = match serde_json::from_str(&body) {
        Ok(profile) => profile,
        Err(error) => {
            return encoded(
                StatusCode::BAD_REQUEST,
                &serde_json::json!({
                    "saved": false,
                    "detail": format!("the profile body could not be read: {error}"),
                }),
            );
        }
    };

    match state.profile_save(name.clone(), profile).await {
        Ok(revision) => encoded(
            StatusCode::OK,
            &serde_json::json!({
                "saved": true,
                "activated": false,
                "name": name,
                "revision": revision,
            }),
        ),
        Err(refused) => encoded(
            StatusCode::UNPROCESSABLE_ENTITY,
            &serde_json::json!({ "saved": false, "detail": refused.detail() }),
        ),
    }
}

async fn api_profile_apply(
    State(state): State<EngineState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    body: String,
) -> Response {
    let request: ApplyRequest = match serde_json::from_str(&body) {
        Ok(request) => request,
        Err(_) => {
            return encoded(
                StatusCode::BAD_REQUEST,
                &serde_json::json!({
                    "applied": false,
                    "detail": "expected {\"revision\": n, \"expected_active_revision\": n|null}",
                }),
            );
        }
    };

    match state
        .profile_apply(
            name.clone(),
            request.revision,
            request.expected_active_revision,
        )
        .await
    {
        Ok(_) => encoded(
            StatusCode::OK,
            &serde_json::json!({
                "applied": true,
                "name": name,
                "revision": request.revision,
                "effective": "at the next evaluation boundary",
            }),
        ),
        Err(refused) => encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({ "applied": false, "detail": refused.detail() }),
        ),
    }
}

async fn api_execution_unwind(
    State(state): State<EngineState>,
    axum::extract::Path(intent): axum::extract::Path<String>,
) -> Response {
    match state.request_unwind(&intent) {
        Ok(()) => encoded(
            StatusCode::ACCEPTED,
            &serde_json::json!({ "requested": true, "intent": intent }),
        ),
        Err(reason) => encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({ "requested": false, "detail": reason }),
        ),
    }
}

async fn api_control(
    State(state): State<EngineState>,
    axum::extract::Path(key): axum::extract::Path<String>,
    body: String,
) -> Response {
    let Some(switch) = Switch::from_key(&key) else {
        return encoded(
            StatusCode::NOT_FOUND,
            &serde_json::json!({ "applied": false, "detail": format!("no switch named {key}") }),
        );
    };
    let request: ControlRequest = match serde_json::from_str(&body) {
        Ok(request) => request,
        Err(_) => {
            return encoded(
                StatusCode::BAD_REQUEST,
                &serde_json::json!({
                    "applied": false,
                    "detail": "expected a JSON body of {\"value\": true|false}",
                }),
            );
        }
    };

    match state.switch_set(switch, request.value).await {
        Ok(view) => encoded(
            StatusCode::OK,
            &serde_json::json!({ "applied": true, "switch": view }),
        ),
        Err(reason) => encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({ "applied": false, "detail": reason }),
        ),
    }
}

fn postback_source(headers: &HeaderMap) -> Option<String> {
    const SOURCE_HEADER: &str = "x-forwarded-for";
    const SOURCE_MAX_CHARS: usize = 120;
    let raw = headers.get(SOURCE_HEADER)?.to_str().ok()?.trim();
    (!raw.is_empty()).then(|| raw.chars().take(SOURCE_MAX_CHARS).collect())
}

async fn dhan_postback(
    State(state): State<EngineState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let bytes = body.len();
    let source = postback_source(&headers);

    if bytes > postback::MAX_POSTBACK_BYTES {
        state.postback(PostbackOutcome::Oversized, bytes);
        return encoded(
            StatusCode::PAYLOAD_TOO_LARGE,
            &serde_json::json!({
                "stored": false,
                "detail": format!("body is {bytes} bytes; the limit is {}",
                                  postback::MAX_POSTBACK_BYTES),
            }),
        );
    }

    match postback::record(&body, source.as_deref()).await {
        Ok(stored) => {
            state.postback(PostbackOutcome::Stored, bytes);
            encoded(
                StatusCode::OK,
                &serde_json::json!({ "stored": true, "day": stored.day, "bytes": stored.bytes }),
            )
        }
        Err(error) => {
            state.postback(PostbackOutcome::Unwritable, bytes);
            eprintln!("cannot store an order postback: {error:#}");
            notify(Severity::Problem, "an order postback could not be stored");
            encoded(
                StatusCode::INTERNAL_SERVER_ERROR,
                &serde_json::json!({ "stored": false, "detail": "cannot store the postback" }),
            )
        }
    }
}

async fn health(State(state): State<EngineState>) -> Response {
    encoded(StatusCode::OK, &liveness(&state.snapshot()))
}

async fn ready(State(state): State<EngineState>) -> Response {
    let readiness = readiness(&state.snapshot(), now_millis());
    let status = if readiness.ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    encoded(status, &readiness)
}

async fn api_state(State(state): State<EngineState>) -> Response {
    encoded(StatusCode::OK, &state.snapshot())
}

#[derive(Debug, Serialize)]
pub(crate) struct StreamFrame {
    pub(crate) published: u64,
    pub(crate) sequence: u64,
    pub(crate) published_at_ms: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) feed_age_ms: Option<u64>,
    pub(crate) feed_silence_limit_ms: u64,
    pub(crate) publish_interval_ms: u64,
    pub(crate) state: Snapshot,
}

pub(crate) fn stream_frame(
    snapshot: Snapshot,
    published: u64,
    now: i64,
    interval: Duration,
) -> StreamFrame {
    let feed_age_ms = snapshot.feed_age_ms(now);
    StreamFrame {
        published,
        sequence: snapshot.sequence,
        published_at_ms: now,
        feed_age_ms,
        feed_silence_limit_ms: FEED_SILENCE_LIMIT_MS,
        publish_interval_ms: interval.as_millis() as u64,
        state: snapshot,
    }
}

struct StreamState {
    engine: EngineState,
    receiver: watch::Receiver<Snapshot>,
    first: bool,
    published: u64,
    last_publish: Option<Instant>,
}

async fn wait_to_publish(
    receiver: &mut watch::Receiver<Snapshot>,
    last_publish: Option<Instant>,
    interval: Duration,
) -> bool {
    let changed = tokio::select! {
        outcome = receiver.changed() => outcome.is_ok(),
        () = tokio::time::sleep(HEARTBEAT) => true,
    };
    if !changed {
        return false;
    }
    if let Some(previous) = last_publish {
        let earliest = previous + interval;
        if Instant::now() < earliest {
            tokio::time::sleep_until(earliest).await;
        }
    }
    true
}

async fn api_stream(
    State(state): State<EngineState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let interval = publish_interval();
    let start = StreamState {
        engine: state.clone(),
        receiver: state.subscribe(),
        first: true,
        published: 0,
        last_publish: None,
    };

    let stream = stream::unfold(start, move |mut state| async move {
        if state.first {
            state.first = false;
        } else if !wait_to_publish(&mut state.receiver, state.last_publish, interval).await {
            return None;
        }
        state.last_publish = Some(Instant::now());
        state.published += 1;

        let mut snapshot = state.receiver.borrow_and_update().clone();
        let now = now_millis();
        state.engine.derive_into(&mut snapshot, now);

        let payload =
            serde_json::to_string(&stream_frame(snapshot, state.published, now, interval))
                .unwrap_or_else(|_| "{}".to_owned());

        Some((
            Ok::<Event, Infallible>(Event::default().data(payload)),
            state,
        ))
    });

    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[cfg(test)]
#[path = "../../tests/server/http.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/server/robots.rs"]
mod robots_tests;
