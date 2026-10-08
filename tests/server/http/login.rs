use super::*;

fn permitted() -> Snapshot {
    let mut snapshot = EngineState::new().snapshot();
    snapshot.settings.live_trading = false;
    snapshot.settings.broker_automated_login = true;
    snapshot.login.browser_configured = true;
    snapshot
}

#[test]
fn a_forced_automated_login_is_refused_while_its_switch_is_off() {
    let mut snapshot = permitted();
    assert_eq!(automated_refusal(&snapshot), None);

    snapshot.settings.broker_automated_login = false;

    let refusal = automated_refusal(&snapshot).expect("the switch governs every automated path");
    assert!(
        refusal.contains("automated login switch is off"),
        "{refusal}"
    );
}

#[test]
fn live_trading_or_a_missing_sidecar_still_refuses_with_the_switch_on() {
    let mut live = permitted();
    live.settings.live_trading = true;
    assert!(automated_refusal(&live).is_some_and(|refusal| refusal.contains("live trading is on")));

    let mut unconfigured = permitted();
    unconfigured.login.browser_configured = false;
    assert!(
        automated_refusal(&unconfigured)
            .is_some_and(|refusal| refusal.contains("DHAN_BROWSER_URL"))
    );
}

async fn body_of(response: Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the response body");
    serde_json::from_slice(&bytes).expect("the response is JSON")
}

fn killed_state() -> EngineState {
    let state = EngineState::new();
    state.switch_in_memory(Switch::Kill, true);
    state.publish_authority();
    state
}

#[tokio::test]
async fn no_console_login_of_any_kind_starts_while_the_kill_switch_is_engaged() {
    for drive in [
        LoginDrive::Manual,
        LoginDrive::Automated,
        LoginDrive::Cached,
    ] {
        let state = killed_state();

        let response = start_login(&state, drive);

        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(body_of(response).await["requested"], false);
        assert!(
            state.take_login_request().is_none(),
            "the engine would have started a {drive:?} login with the kill switch engaged"
        );
    }
}

#[tokio::test]
async fn the_helper_account_cannot_be_logged_in_from_the_console_while_killed() {
    let state = killed_state();

    let response = api_dhan_helper_login(State(state.clone())).await;

    assert_eq!(response.status(), StatusCode::CONFLICT);
    let body = body_of(response).await;
    assert_eq!(body["requested"], false);
    assert!(
        body["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("kill switch")),
        "{body}"
    );
}

#[test]
fn live_trading_refuses_an_automated_login_and_points_at_the_switch_that_lifts_it() {
    let mut live = permitted();
    live.settings.live_trading = true;

    let refusal = automated_refusal(&live).expect("live trading refuses");

    assert!(refusal.contains("Turn Live Trading off first"), "{refusal}");
    assert!(
        !refusal.contains("kill switch"),
        "the kill switch no longer opens a login: {refusal}"
    );
}
