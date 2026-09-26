use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;

use crate::telegram::inbound::seed::{self, Enrolment};

use super::encoded;

async fn enrolled(create: fn(&std::path::Path, &str) -> anyhow::Result<Enrolment>) -> Response {
    let outcome =
        tokio::task::spawn_blocking(move || create(&seed::path(), &seed::account_label()))
            .await
            .map_err(|error| anyhow::anyhow!("the enrolment task failed: {error}"))
            .and_then(|result| result);
    let mut response = match outcome {
        Ok(enrolment) => encoded(
            StatusCode::OK,
            &serde_json::json!({ "enrolled": true, "enrolment": enrolment }),
        ),
        Err(error) => encoded(
            StatusCode::CONFLICT,
            &serde_json::json!({ "enrolled": false, "detail": format!("{error:#}") }),
        ),
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub(super) async fn api_telegram_enrol() -> Response {
    enrolled(seed::enrol).await
}

pub(super) async fn api_telegram_enrol_reset() -> Response {
    enrolled(seed::reset).await
}
