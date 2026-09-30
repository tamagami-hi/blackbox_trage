use std::future::Future;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::encoded;
use crate::box_arbitrage::execution::postback;
use crate::server::state::{EngineState, PostbackOutcome};
use crate::telegram::{Notice, Topic};

pub(super) async fn api_execution_unwind(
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

pub(super) async fn api_execution_exit(
    State(state): State<EngineState>,
    axum::extract::Path(intent): axum::extract::Path<String>,
) -> Response {
    match state.request_exit(&intent) {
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

fn postback_source(headers: &HeaderMap) -> Option<String> {
    const SOURCE_HEADER: &str = "x-forwarded-for";
    const SOURCE_MAX_CHARS: usize = 120;
    let raw = headers.get(SOURCE_HEADER)?.to_str().ok()?.trim();
    (!raw.is_empty()).then(|| raw.chars().take(SOURCE_MAX_CHARS).collect())
}

pub(super) async fn dhan_postback(
    State(state): State<EngineState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let source = postback_source(&headers);
    receive(&state, body, source, |body, source| async move {
        postback::record(&body, source.as_deref()).await
    })
    .await
}

pub(super) async fn receive<Store, Stored>(
    state: &EngineState,
    body: String,
    source: Option<String>,
    store: Store,
) -> Response
where
    Store: FnOnce(String, Option<String>) -> Stored,
    Stored: Future<Output = anyhow::Result<postback::Stored>>,
{
    let bytes = body.len();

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

    match store(body, source).await {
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
            Notice::problem(Topic::Execution, "an order postback could not be stored")
                .error(format!("{error:#}"))
                .next(
                    "the reply to Dhan was HTTP 500; whether Dhan redelivers is not documented, so \
                     treat that order's state as unknown until it is read back from Dhan",
                )
                .send();
            encoded(
                StatusCode::INTERNAL_SERVER_ERROR,
                &serde_json::json!({ "stored": false, "detail": "cannot store the postback" }),
            )
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/http/postbacks.rs"]
mod tests;
