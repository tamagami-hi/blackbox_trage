use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;

use super::encoded;
use crate::control::Switch;
use crate::server::state::EngineState;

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

pub(super) async fn api_profiles(State(state): State<EngineState>) -> Response {
    let listed = state.profile_catalogue();
    encoded(StatusCode::OK, &serde_json::json!({ "profiles": listed }))
}

pub(super) async fn api_profile_latest(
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

pub(super) async fn api_profile_save(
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

pub(super) async fn api_profile_apply(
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

pub(super) async fn api_control(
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
