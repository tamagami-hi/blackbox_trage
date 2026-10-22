mod algorithms;
mod calendar;
mod callback_page;
mod execution;
mod login;
mod profiles;
mod spectator;
mod stream;
mod telegram;
mod trades;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

use self::execution::{api_execution_exit, api_execution_unwind, dhan_postback};
use self::login::{api_dhan_login, api_dhan_login_automated, api_dhan_login_cached, dhan_callback};
use self::profiles::{
    api_control, api_profile_apply, api_profile_latest, api_profile_save, api_profiles,
};
pub(crate) use self::stream::tab_frames;
use self::stream::{api_activity, api_state, api_stream, health, ready};
use self::telegram::{api_telegram_enrol, api_telegram_enrol_reset};
use self::trades::api_trades;
use crate::box_arbitrage::execution::postback;
use crate::dhan::dhan_oauth::callback;
use crate::server::state::{EngineState, PROFILE, Phase, Snapshot};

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
        .route("/api/dhan/helper/login", post(login::api_dhan_helper_login))
        .route("/api/dhan/login/cached", post(api_dhan_login_cached))
        .route("/api/control/{switch}", post(api_control))
        .route(
            "/api/algorithms/{key}/on",
            post(algorithms::api_algorithm_on),
        )
        .route(
            "/api/algorithms/{key}/mode",
            post(algorithms::api_algorithm_mode),
        )
        .route(callback_page::STYLE_PATH, get(callback_page::style))
        .route(callback_page::SCRIPT_PATH, get(callback_page::script))
        .route("/api/telegram/enrol", post(api_telegram_enrol))
        .route("/api/telegram/enrol/reset", post(api_telegram_enrol_reset))
        .route("/api/profiles", get(api_profiles))
        .route(
            "/api/profiles/{name}",
            get(api_profile_latest).post(api_profile_save),
        )
        .route("/api/profiles/{name}/apply", post(api_profile_apply))
        .route("/api/calendar/holidays", post(calendar::api_holiday_add))
        .route("/api/calendar/sessions", post(calendar::api_session_add))
        .route(
            "/api/calendar/{day}",
            axum::routing::delete(calendar::api_calendar_remove),
        )
        .route("/api/activity", get(api_activity))
        .route("/api/trades", get(api_trades))
        .route("/api/execution/{intent}/unwind", post(api_execution_unwind))
        .route("/api/execution/{intent}/exit", post(api_execution_exit));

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

    let api = api
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            spectator::guard,
        ))
        .with_state(state);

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

#[cfg(test)]
use self::stream::stream_frame;

#[cfg(test)]
#[path = "../../../tests/server/http.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/server/robots.rs"]
mod robots_tests;
