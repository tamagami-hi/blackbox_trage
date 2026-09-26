use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;

use crate::server::state::EngineState;

use super::encoded;

pub(crate) const SPECTATOR_DETAIL: &str = "the website is in spectator mode, set from Telegram: it \
                                           shows everything and changes nothing; send /master \
                                           with the authenticator code to change it";

pub(crate) fn refuses(method: &Method, path: &str, console_master: bool) -> bool {
    let changes_something = !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
    !console_master && changes_something && path.starts_with("/api/")
}

pub(super) async fn guard(
    State(state): State<EngineState>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let mutating = refuses(&method, &path, false);
    if mutating && refuses(&method, &path, state.console_master()) {
        return encoded(
            StatusCode::LOCKED,
            &serde_json::json!({
                "applied": false,
                "requested": false,
                "enrolled": false,
                "detail": SPECTATOR_DETAIL,
            }),
        );
    }
    next.run(request).await
}

#[cfg(test)]
#[path = "../../../tests/server/http/spectator.rs"]
mod tests;
