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
