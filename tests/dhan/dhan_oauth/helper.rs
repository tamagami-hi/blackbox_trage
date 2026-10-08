use super::*;
use crate::dhan::pacing::Ceilings;

fn pacer() -> Pacer {
    Pacer::new(Ceilings::documented().expect("the documented ceilings are consistent")).0
}

fn killed_engine() -> EngineState {
    let engine = EngineState::new();
    engine.switch_in_memory(Switch::Kill, true);
    engine.publish_authority();
    engine
}

#[tokio::test]
async fn the_helper_does_not_attempt_a_login_while_the_kill_switch_is_engaged() {
    let engine = killed_engine();
    let mut attempts = 0u32;

    let logged_in = attempt(&engine, &pacer(), &mut attempts).await;

    assert!(!logged_in);
    assert_eq!(
        attempts, 0,
        "an attempt that never reached Dhan was counted against the day's five"
    );
    assert_eq!(
        engine.snapshot().helper.state,
        HelperState::default(),
        "the helper's state moved as if a login had started"
    );
}

#[tokio::test(start_paused = true)]
async fn the_login_window_gives_way_to_the_kill_switch_at_once() {
    let engine = killed_engine();
    let mut attempts = 0u32;

    let window = tokio::time::timeout(
        Duration::from_secs(3),
        in_window(&engine, &pacer(), &mut attempts),
    )
    .await
    .expect("a killed engine is still waiting inside the helper's login window");

    assert!(matches!(window, Window::Killed));
    assert_eq!(attempts, 0);
}

#[tokio::test(start_paused = true)]
async fn the_helper_waits_for_the_kill_switch_to_lift_and_not_a_moment_longer() {
    let engine = killed_engine();
    let waiting = {
        let engine = engine.clone();
        tokio::spawn(async move { until_lifted(&engine).await })
    };
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(!waiting.is_finished());

    engine.switch_in_memory(Switch::Kill, false);
    engine.publish_authority();
    tokio::time::sleep(Duration::from_millis(10)).await;

    assert!(waiting.is_finished());
}
