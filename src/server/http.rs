use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::{
    Router,
    extract::State,
    http::{StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::get,
};
use futures_util::stream::{self, Stream};
use serde::Serialize;
use tokio::sync::watch;
use tokio::time::Instant;
use tower_http::services::{ServeDir, ServeFile};

use crate::server::state::{
    EngineState, FEED_SILENCE_LIMIT_MS, PROFILE, Phase, Snapshot, now_millis,
};

const DEFAULT_ADDR: &str = "0.0.0.0:8081";
const ADDR_VARIABLE: &str = "BLACKBOX_HTTP_ADDR";
const CONSOLE_ROOT: &str = "ui/dist";
const PUBLISH_INTERVAL_VARIABLE: &str = "BLACKBOX_PUBLISH_INTERVAL_MS";
const DEFAULT_PUBLISH_INTERVAL_MS: u64 = 250;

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
    let api = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/api/state", get(api_state))
        .route("/api/stream", get(api_stream))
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

    if snapshot.phase == Phase::AuthFailed {
        reasons.push("the broker rejected authentication");
    }
    if snapshot.phase == Phase::InstrumentsFailed {
        reasons.push("the instrument universe could not be built");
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
    pub(crate) sequence: u64,
    pub(crate) published_at_ms: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) feed_age_ms: Option<u64>,
    pub(crate) feed_silence_limit_ms: u64,
    pub(crate) publish_interval_ms: u64,
    pub(crate) state: Snapshot,
}

pub(crate) fn stream_frame(snapshot: Snapshot, now: i64, interval: Duration) -> StreamFrame {
    let feed_age_ms = snapshot.feed_age_ms(now);
    StreamFrame {
        sequence: snapshot.sequence,
        published_at_ms: now,
        feed_age_ms,
        feed_silence_limit_ms: FEED_SILENCE_LIMIT_MS,
        publish_interval_ms: interval.as_millis() as u64,
        state: snapshot,
    }
}

struct StreamState {
    receiver: watch::Receiver<Snapshot>,
    first: bool,
    last_publish: Option<Instant>,
}

async fn wait_to_publish(
    receiver: &mut watch::Receiver<Snapshot>,
    last_publish: Option<Instant>,
    interval: Duration,
) -> bool {
    if receiver.changed().await.is_err() {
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
        receiver: state.subscribe(),
        first: true,
        last_publish: None,
    };

    let stream = stream::unfold(start, move |mut state| async move {
        if state.first {
            state.first = false;
        } else if !wait_to_publish(&mut state.receiver, state.last_publish, interval).await {
            return None;
        }
        state.last_publish = Some(Instant::now());

        let mut snapshot = state.receiver.borrow_and_update().clone();
        let now = now_millis();
        snapshot.uptime_seconds = (now - snapshot.started_at_ms) / 1_000;

        let payload = serde_json::to_string(&stream_frame(snapshot, now, interval))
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
