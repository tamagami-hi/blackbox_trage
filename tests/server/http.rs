use super::*;

use crate::market_data::Coverage;
use crate::server::state::{EngineState, Phase};

fn engine() -> EngineState {
    EngineState::new()
}

#[test]
fn readiness_names_every_reason_it_is_not_ready() {
    let engine = engine();
    let readiness = readiness(&engine.snapshot(), now_millis());

    assert!(!readiness.ready);
    assert!(
        readiness
            .reasons
            .contains(&"the engine is not in a ready phase")
    );
    assert!(
        readiness
            .reasons
            .contains(&"no instrument universe is loaded")
    );
    assert!(
        readiness
            .reasons
            .contains(&"the market feed is not connected")
    );
    assert!(!readiness.catalog_loaded);
    assert_eq!(readiness.feed_age_ms, None, "no frame has arrived yet");
}

#[test]
fn a_failed_login_is_reported_as_its_own_reason_not_as_a_feed_fault() {
    let engine = engine();
    engine.set_phase(Phase::AuthFailed, "missing DHAN_CLIENT_ID");

    let readiness = readiness(&engine.snapshot(), now_millis());

    assert!(
        readiness
            .reasons
            .contains(&"the broker rejected authentication"),
        "a configuration fault must be distinguishable from a disconnect"
    );
    assert_eq!(readiness.detail, "missing DHAN_CLIENT_ID");
    assert_eq!(readiness.phase, "auth failed");
}

#[test]
fn liveness_answers_for_a_process_that_is_not_ready() {
    let engine = engine();
    engine.set_phase(Phase::AuthFailed, "no credentials");

    let liveness = liveness(&engine.snapshot());

    assert!(
        liveness.alive,
        "liveness must not depend on the broker; rolling back cannot fix a missing credential"
    );
    assert_eq!(liveness.phase, "auth failed");
    assert!(matches!(liveness.profile, "debug" | "release"));
}

#[test]
fn every_state_change_advances_the_sequence_so_a_client_can_see_a_gap() {
    let engine = engine();
    assert_eq!(engine.snapshot().sequence, 0);

    engine.set_phase(Phase::Authenticating, "");
    assert_eq!(engine.snapshot().sequence, 1);

    engine.feed_connected();
    engine.feed_frame(64, Coverage::default(), &[], None);
    let snapshot = engine.snapshot();

    assert_eq!(snapshot.sequence, 3);
    assert_eq!(snapshot.feed.frames, 1);
    assert_eq!(snapshot.feed.bytes, 64);
}

#[test]
fn a_frame_carries_the_limits_the_client_must_not_hardcode() {
    let engine = engine();
    engine.feed_connected();
    engine.feed_frame(16, Coverage::default(), &[], None);

    let snapshot = engine.snapshot();
    let at = snapshot
        .feed
        .last_frame_at_ms
        .expect("a frame was recorded");
    let frame = stream_frame(snapshot, 1, at + 1_500, Duration::from_millis(250));

    assert_eq!(frame.feed_age_ms, Some(1_500));
    assert_eq!(frame.feed_silence_limit_ms, FEED_SILENCE_LIMIT_MS);
    assert_eq!(
        frame.publish_interval_ms, 250,
        "the client reads the publish rate from the server rather than assuming one"
    );
    assert_eq!(frame.sequence, frame.state.sequence);
}

#[test]
fn the_publish_interval_never_resolves_to_zero() {
    let interval = publish_interval();
    assert!(
        interval > Duration::ZERO,
        "a zero interval would busy-loop the stream on a two-core box"
    );
}

#[test]
fn the_console_root_resolves_under_the_runtime_home() {
    let root = console_root();
    assert!(
        root.ends_with("ui/dist"),
        "the console is served from the built bundle, not from source"
    );
}
