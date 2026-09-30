use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::StreamExt;
use futures_util::stream::{self, Stream};
use serde::Serialize;
use tokio::sync::watch;
use tokio::time::Instant;

use super::{HEARTBEAT, encoded, liveness, publish_interval, readiness};
use crate::server::state::hub::Frame;
use crate::server::state::{EngineState, FEED_SILENCE_LIMIT_MS, Snapshot, now_millis};
use crate::storage::activity;

pub(super) fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key && !value.is_empty()).then(|| value.to_owned())
    })
}

pub(super) async fn api_activity(RawQuery(query): RawQuery) -> Response {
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

pub(super) async fn health(State(state): State<EngineState>) -> Response {
    encoded(StatusCode::OK, &liveness(&state.snapshot()))
}

pub(super) async fn ready(State(state): State<EngineState>) -> Response {
    let readiness = readiness(&state.snapshot(), now_millis());
    let status = if readiness.ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    encoded(status, &readiness)
}

pub(super) async fn api_state(State(state): State<EngineState>) -> Response {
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
    pub(crate) heartbeat_ms: u64,
    pub(crate) ready: bool,
    pub(crate) ready_reasons: Vec<&'static str>,
    pub(crate) state: Snapshot,
}

pub(crate) fn stream_frame(
    snapshot: Snapshot,
    published: u64,
    now: i64,
    interval: Duration,
) -> StreamFrame {
    let feed_age_ms = snapshot.feed_age_ms(now);
    let ready = readiness(&snapshot, now);
    StreamFrame {
        published,
        sequence: snapshot.sequence,
        published_at_ms: now,
        feed_age_ms,
        feed_silence_limit_ms: FEED_SILENCE_LIMIT_MS,
        publish_interval_ms: interval.as_millis() as u64,
        heartbeat_ms: HEARTBEAT.as_millis() as u64,
        ready: ready.ready,
        ready_reasons: ready.reasons,
        state: snapshot,
    }
}

async fn publish(engine: EngineState) {
    let interval = publish_interval();
    let hub = engine.hub();
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut published = 0u64;
    let mut last: Option<((u64, u64), Instant)> = None;
    loop {
        if hub.subscribers() == 0 {
            last = None;
            hub.woken().await;
        }
        let woken = tokio::select! {
            _ = ticks.tick() => false,
            () = hub.woken() => true,
        };
        let fingerprint = engine.fingerprint();
        let due =
            woken || last.is_none_or(|(seen, at)| seen != fingerprint || at.elapsed() >= HEARTBEAT);
        if !due || hub.subscribers() == 0 {
            continue;
        }
        let snapshot = engine.snapshot();
        published += 1;
        let now = now_millis();
        let payload = serde_json::to_string(&stream_frame(snapshot, published, now, interval))
            .unwrap_or_else(|_| "{}".to_owned());
        hub.publish(Arc::from(payload));
        last = Some((engine.fingerprint(), Instant::now()));
    }
}

pub(crate) fn tab_frames(state: EngineState) -> impl Stream<Item = Arc<str>> {
    stream::unfold((state, None), |(state, receiver)| async move {
        let mut receiver: watch::Receiver<Frame> = match receiver {
            Some(receiver) => receiver,
            None => {
                if state.hub().starts() {
                    drop(tokio::spawn(publish(state.clone())));
                }
                let receiver = state.hub().subscribe();
                state.hub().wake();
                receiver
            }
        };
        loop {
            receiver.changed().await.ok()?;
            let frame = receiver.borrow_and_update().clone();
            if let Some(payload) = frame {
                return Some((payload, (state, Some(receiver))));
            }
        }
    })
}

pub(super) async fn api_stream(
    State(state): State<EngineState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let frames =
        tab_frames(state).map(|payload| Ok::<Event, Infallible>(Event::default().data(&*payload)));
    Sse::new(frames).keep_alive(KeepAlive::default())
}
