use std::convert::Infallible;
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
        heartbeat_ms: HEARTBEAT.as_millis() as u64,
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

pub(crate) fn tab_frames(state: EngineState) -> impl Stream<Item = String> {
    let interval = publish_interval();
    let start = StreamState {
        engine: state.clone(),
        receiver: state.subscribe(),
        first: true,
        published: 0,
        last_publish: None,
    };

    stream::unfold(start, move |mut state| async move {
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

        Some((payload, state))
    })
}

pub(super) async fn api_stream(
    State(state): State<EngineState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let frames =
        tab_frames(state).map(|payload| Ok::<Event, Infallible>(Event::default().data(payload)));
    Sse::new(frames).keep_alive(KeepAlive::default())
}
