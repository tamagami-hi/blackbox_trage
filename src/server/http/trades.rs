use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::response::Response;

use super::encoded;
use super::stream::query_value;
use crate::collector::day;
use crate::market::clock;

pub(super) async fn api_trades(RawQuery(query): RawQuery) -> Response {
    let wanted = match query_value(&query.unwrap_or_default(), "day") {
        Some(day) => day,
        None => match crate::market::ist_today() {
            Ok(today) => today,
            Err(error) => {
                return encoded(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({ "detail": format!("cannot tell today's date: {error:#}") }),
                );
            }
        },
    };
    if clock::day_number_of(&wanted).is_err() {
        return encoded(
            StatusCode::BAD_REQUEST,
            &serde_json::json!({ "detail": "the day must be YYYY-MM-DD" }),
        );
    }
    match tokio::task::spawn_blocking(move || day::read(&wanted)).await {
        Ok(Ok(read)) => encoded(StatusCode::OK, &read),
        Ok(Err(error)) => encoded(
            StatusCode::INTERNAL_SERVER_ERROR,
            &serde_json::json!({ "detail": format!("{error:#}") }),
        ),
        Err(error) => encoded(
            StatusCode::INTERNAL_SERVER_ERROR,
            &serde_json::json!({ "detail": format!("the trade read did not finish: {error}") }),
        ),
    }
}
