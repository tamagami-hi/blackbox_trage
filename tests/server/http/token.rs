use super::*;
use crate::control::Switch;

async fn body_of(response: Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the response body");
    serde_json::from_slice(&bytes).expect("the response is JSON")
}

#[tokio::test]
async fn no_token_request_of_any_kind_is_taken_while_the_kill_switch_is_engaged() {
    for asked in [TokenRequest::Fetch, TokenRequest::Cached] {
        let state = EngineState::new();
        state.switch_in_memory(Switch::Kill, true);

        let response = request(&state, asked);

        assert_eq!(response.status(), StatusCode::CONFLICT);
        let body = body_of(response).await;
        assert_eq!(body["requested"], false);
        assert_eq!(body["detail"], KILLED_NO_TOKEN);
        assert!(
            state.take_token_request().is_none(),
            "the engine would have fetched with the kill switch engaged"
        );
    }
}

#[tokio::test]
async fn a_fetch_is_handed_to_the_engine_and_a_cached_start_needs_a_cached_token() {
    let state = EngineState::new();

    let fetched = request(&state, TokenRequest::Fetch);
    assert_eq!(fetched.status(), StatusCode::ACCEPTED);
    assert_eq!(state.take_token_request(), Some(TokenRequest::Fetch));

    let cached = request(&state, TokenRequest::Cached);
    assert_eq!(
        cached.status(),
        StatusCode::CONFLICT,
        "nothing is cached in a fresh engine"
    );
    assert!(state.take_token_request().is_none());
}
