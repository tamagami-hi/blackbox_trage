use super::*;
use crate::control::Switch;

async fn body_of(response: Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the response body");
    serde_json::from_slice(&bytes).expect("the response is JSON")
}

#[tokio::test]
async fn an_unknown_algorithm_is_not_found() {
    let response = api_algorithm_on(
        State(EngineState::new()),
        Path("iv_blast".to_owned()),
        r#"{"value": true}"#.to_owned(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_body_that_is_not_the_request_is_refused_before_anything_is_decided() {
    for body in [r#"{"mode": "real"}"#, r#"{"mode": "Live"}"#, "live", "{}"] {
        let response = api_algorithm_mode(
            State(EngineState::new()),
            Path("box_arbitrage".to_owned()),
            body.to_owned(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{body}");
    }
}

#[tokio::test]
async fn a_killed_engine_refuses_live_with_the_reason_and_writes_nothing() {
    let state = EngineState::new();
    state.switch_in_memory(Switch::Kill, true);

    let response = api_algorithm_mode(
        State(state.clone()),
        Path("box_arbitrage".to_owned()),
        r#"{"mode": "live"}"#.to_owned(),
    )
    .await;

    assert_eq!(response.status(), StatusCode::CONFLICT);
    let body = body_of(response).await;
    assert_eq!(body["applied"], false);
    assert_eq!(body["detail"], crate::control::algorithm_refusals::KILLED);
    assert_eq!(
        state.snapshot().settings.algorithms.box_arbitrage.mode,
        Mode::Paper
    );
}

#[tokio::test]
async fn a_choice_already_in_force_answers_with_it_and_writes_nothing() {
    let response = api_algorithm_mode(
        State(EngineState::new()),
        Path("box_arbitrage".to_owned()),
        r#"{"mode": "paper"}"#.to_owned(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_of(response).await;
    assert_eq!(body["applied"], true);
    assert_eq!(body["algorithm"]["mode"], "paper");
    assert_eq!(body["algorithm"]["key"], "box_arbitrage");
}
