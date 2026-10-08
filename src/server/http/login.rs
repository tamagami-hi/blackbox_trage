use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::Response;

use super::encoded;
use crate::control::Switch;
use crate::dhan::dhan_oauth::{KILLED_NO_LOGIN, callback};
use crate::pipeline::Stage;
use crate::server::state::{EngineState, EventKind, LoginDrive, Snapshot};

pub(super) async fn dhan_callback(RawQuery(query): RawQuery) -> Response {
    super::callback_page::page(&callback::deliver(&query.unwrap_or_default()))
}

pub(super) async fn api_dhan_login(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Manual)
}

pub(super) async fn api_dhan_login_automated(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Automated)
}

pub(super) async fn api_dhan_helper_login(State(state): State<EngineState>) -> Response {
    if state.switch_value(Switch::Kill) {
        return encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({ "requested": false, "detail": KILLED_NO_LOGIN }),
        );
    }
    if !crate::dhan::dhan_oauth::helper::configured() {
        return encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({
                "requested": false,
                "detail": "the helper account is not configured in .env",
            }),
        );
    }
    state.request_helper_login();
    state.note(
        EventKind::Login,
        "a helper account login was requested from the console",
    );
    encoded(
        StatusCode::ACCEPTED,
        &serde_json::json!({ "requested": true }),
    )
}

pub(super) async fn api_dhan_login_cached(State(state): State<EngineState>) -> Response {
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

pub(super) fn automated_refusal(snapshot: &Snapshot) -> Option<&'static str> {
    if snapshot.settings.value(Switch::LiveTrading) {
        return Some(
            "live trading is on; re-authenticating now could invalidate the token the live \
             session is trading on. Turn Live Trading off first if this is deliberate.",
        );
    }
    if !snapshot.settings.value(Switch::BrokerAutomatedLogin) {
        return Some(
            "the broker automated login switch is off, so a forced automated login is refused \
             too; turn the switch on, or log in manually",
        );
    }
    if !snapshot.login.browser_configured {
        return Some(
            "DHAN_BROWSER_URL is not set, so there is no sidecar to drive the consent page",
        );
    }
    None
}

fn start_login(state: &EngineState, drive: LoginDrive) -> Response {
    if state.switch_value(Switch::Kill) {
        return refused(state, KILLED_NO_LOGIN);
    }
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

    if drive == LoginDrive::Automated
        && let Some(detail) = automated_refusal(&snapshot)
    {
        return refused(state, detail);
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
                    "the sidecar will drive the consent page now, outside the login window if \
                     need be; watch the pipeline for auto login",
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

#[cfg(test)]
#[path = "../../../tests/server/http/login.rs"]
mod tests;
