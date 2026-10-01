use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;

use super::encoded;
use crate::market::calendar::Session;
use crate::market::clock;
use crate::server::state::{EngineState, EventKind};

#[derive(serde::Deserialize)]
struct HolidayRequest {
    day: String,
}

#[derive(serde::Deserialize)]
struct SessionRequest {
    day: String,
    opens_minute: i64,
    closes_minute: i64,
}

fn not_past(day: &str) -> Result<(), String> {
    let wanted = clock::day_number_of(day).map_err(|_| "the day must be YYYY-MM-DD".to_owned())?;
    if wanted < clock::ist_day_number(clock::now_seconds()) {
        return Err(format!("{day} has already passed"));
    }
    Ok(())
}

fn answered(state: &EngineState, changed: Result<(), String>, note: String) -> Response {
    match changed {
        Ok(()) => {
            state.note(EventKind::Phase, note);
            encoded(StatusCode::OK, &serde_json::json!({ "saved": true }))
        }
        Err(detail) => encoded(
            StatusCode::BAD_REQUEST,
            &serde_json::json!({ "saved": false, "detail": detail }),
        ),
    }
}

fn read<Body: serde::de::DeserializeOwned>(body: &str) -> Result<Body, String> {
    serde_json::from_str(body).map_err(|error| format!("unreadable body: {error}"))
}

pub(super) async fn api_holiday_add(State(state): State<EngineState>, body: String) -> Response {
    let asked: HolidayRequest = match read(&body) {
        Ok(asked) => asked,
        Err(detail) => return answered(&state, Err(detail), String::new()),
    };
    let changed = not_past(&asked.day)
        .and_then(|()| state.change_calendar(|special| special.add_holiday(&asked.day)));
    let note = format!("{} added as a special market holiday", asked.day);
    answered(&state, changed, note)
}

pub(super) async fn api_session_add(State(state): State<EngineState>, body: String) -> Response {
    let asked: SessionRequest = match read(&body) {
        Ok(asked) => asked,
        Err(detail) => return answered(&state, Err(detail), String::new()),
    };
    let session = Session {
        opens_minute: asked.opens_minute,
        closes_minute: asked.closes_minute,
    };
    let changed = not_past(&asked.day)
        .and_then(|()| state.change_calendar(|special| special.add_session(&asked.day, session)));
    let note = format!(
        "{} added as a special trading session, {:02}:{:02} to {:02}:{:02} IST",
        asked.day,
        asked.opens_minute / 60,
        asked.opens_minute % 60,
        asked.closes_minute / 60,
        asked.closes_minute % 60
    );
    answered(&state, changed, note)
}

pub(super) async fn api_calendar_remove(
    State(state): State<EngineState>,
    Path(day): Path<String>,
) -> Response {
    let changed = state.change_calendar(|special| Ok(special.without(&day)));
    let note = format!("{day} removed from the special calendar");
    answered(&state, changed, note)
}
