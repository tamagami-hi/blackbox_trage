use axum::extract::{RawQuery, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use super::encoded;
use crate::control::Switch;
use crate::dhan_api::dhan_oauth::callback::{self, Delivery};
use crate::pipeline::Stage;
use crate::server::state::{EngineState, EventKind, LoginDrive, Snapshot};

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

pub(super) async fn dhan_callback(RawQuery(query): RawQuery) -> Response {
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

pub(super) async fn api_dhan_login(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Manual)
}

pub(super) async fn api_dhan_login_automated(State(state): State<EngineState>) -> Response {
    start_login(&state, LoginDrive::Automated)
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
             session is trading on. Use the kill switch first if this is deliberate.",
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
