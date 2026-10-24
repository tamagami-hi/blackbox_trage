use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;

use super::encoded;
use crate::control::Switch;
use crate::dhan::token::KILLED_NO_TOKEN;
use crate::pipeline::Stage;
use crate::server::state::{EngineState, EventKind, TokenRequest};

pub(super) async fn api_token_fetch(State(state): State<EngineState>) -> Response {
    request(&state, TokenRequest::Fetch)
}

pub(super) async fn api_token_cached(State(state): State<EngineState>) -> Response {
    request(&state, TokenRequest::Cached)
}

fn refused(state: &EngineState, detail: &str) -> Response {
    state.stage_blocked(Stage::TokenFetch, detail);
    state.note(EventKind::Token, format!("token request refused: {detail}"));
    encoded(
        StatusCode::CONFLICT,
        &serde_json::json!({ "requested": false, "detail": detail }),
    )
}

pub(super) fn request(state: &EngineState, request: TokenRequest) -> Response {
    if state.switch_value(Switch::Kill) {
        return refused(state, KILLED_NO_TOKEN);
    }
    let snapshot = state.snapshot();
    if snapshot.token.pending {
        return encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({
                "requested": false,
                "detail": "a token fetch is already in progress",
            }),
        );
    }
    if request == TokenRequest::Cached && snapshot.token.cached.is_none() {
        return refused(
            state,
            "no cached token is on disk, or it expires within five minutes; there is nothing to \
             start from",
        );
    }
    state.request_token(request);
    encoded(
        StatusCode::ACCEPTED,
        &serde_json::json!({
            "requested": true,
            "detail": match request {
                TokenRequest::Cached =>
                    "the engine will start from the cached token without asking the broker login \
                     service",
                TokenRequest::Fetch =>
                    "the engine will fetch the token from the broker login service now, clearing \
                     a stop left by an earlier refusal",
            },
        }),
    )
}

#[cfg(test)]
#[path = "../../../tests/server/http/token.rs"]
mod tests;
