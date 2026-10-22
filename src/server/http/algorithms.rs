use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;

use super::encoded;
use crate::box_arbitrage::execution::records::Mode;
use crate::control::algorithm_refusals::Change;
use crate::control::algorithms::Algorithm;
use crate::server::state::EngineState;

#[derive(serde::Deserialize)]
struct OnRequest {
    value: bool,
}

#[derive(serde::Deserialize)]
struct ModeRequest {
    mode: Mode,
}

pub(super) async fn api_algorithm_on(
    State(state): State<EngineState>,
    Path(key): Path<String>,
    body: String,
) -> Response {
    match serde_json::from_str::<OnRequest>(&body) {
        Ok(request) => apply(&state, &key, Change::On(request.value)).await,
        Err(_) => bad_request("expected a JSON body of {\"value\": true|false}"),
    }
}

pub(super) async fn api_algorithm_mode(
    State(state): State<EngineState>,
    Path(key): Path<String>,
    body: String,
) -> Response {
    match serde_json::from_str::<ModeRequest>(&body) {
        Ok(request) => apply(&state, &key, Change::Mode(request.mode)).await,
        Err(_) => bad_request("expected a JSON body of {\"mode\": \"paper\"|\"live\"}"),
    }
}

async fn apply(state: &EngineState, key: &str, change: Change) -> Response {
    let Some(algorithm) = Algorithm::from_key(key) else {
        return encoded(
            StatusCode::NOT_FOUND,
            &serde_json::json!({ "applied": false, "detail": format!("no algorithm named {key}") }),
        );
    };
    match state.algorithm_set(algorithm, change).await {
        Ok(chosen) => encoded(
            StatusCode::OK,
            &serde_json::json!({
                "applied": true,
                "algorithm": { "key": algorithm.key(), "on": chosen.on, "mode": chosen.mode },
            }),
        ),
        Err(reason) => encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({ "applied": false, "detail": reason }),
        ),
    }
}

fn bad_request(detail: &str) -> Response {
    encoded(
        StatusCode::BAD_REQUEST,
        &serde_json::json!({ "applied": false, "detail": detail }),
    )
}

#[cfg(test)]
#[path = "../../../tests/server/http/algorithms.rs"]
mod tests;
