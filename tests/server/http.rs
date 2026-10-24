use super::*;

use std::time::Duration;

use crate::market_data::{Coverage, Staleness};
use crate::server::state::{EngineState, FEED_SILENCE_LIMIT_MS, Phase, now_millis};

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
fn a_missing_token_is_reported_as_its_own_reason_not_as_a_feed_fault() {
    let engine = engine();
    engine.set_phase(Phase::AuthFailed, "missing DHAN_CLIENT_ID");

    let readiness = readiness(&engine.snapshot(), now_millis());

    assert!(
        readiness
            .reasons
            .contains(&"no Dhan token from the broker login service"),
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
fn every_console_change_advances_the_sequence_and_a_frame_is_counted_on_the_wire() {
    let engine = engine();
    assert_eq!(engine.snapshot().sequence, 0);

    engine.set_phase(Phase::Authenticating, "");
    assert_eq!(engine.snapshot().sequence, 1);

    engine.feed_connected();
    engine.feed_frame(64, Coverage::default(), &[], None, now_millis());
    let snapshot = engine.snapshot();

    assert_eq!(
        snapshot.sequence, 2,
        "a frame never takes the console's lock (CON-8), so it is not a console change"
    );
    assert_eq!(snapshot.feed.frames, 1);
    assert_eq!(snapshot.feed.bytes, 64);
}

#[test]
fn a_frame_carries_the_limits_the_client_must_not_hardcode() {
    let engine = engine();
    engine.feed_connected();
    engine.feed_frame(16, Coverage::default(), &[], None, now_millis());

    let snapshot = engine.snapshot();
    let at = snapshot
        .feed
        .last_frame_at_ms
        .expect("a frame was recorded");
    let frame = stream_frame(snapshot, 1, at + 1_500, Duration::from_millis(250));

    assert_eq!(frame.feed_age_ms, Some(1_500));
    assert_eq!(frame.feed_silence_limit_ms, FEED_SILENCE_LIMIT_MS);
    assert_eq!(
        frame.heartbeat_ms, 1_000,
        "an idle stream publishes at the heartbeat, so the console must know it to judge silence"
    );
    assert_eq!(
        frame.publish_interval_ms, 250,
        "the client reads the publish rate from the server rather than assuming one"
    );
    assert_eq!(frame.sequence, frame.state.sequence);
    let checked = readiness(&frame.state, at + 1_500);
    assert_eq!(
        (frame.ready, frame.ready_reasons.clone()),
        (checked.ready, checked.reasons),
        "every frame carries the readiness /ready would give, with its reasons (CON-4)"
    );
    assert!(
        !frame.ready_reasons.is_empty(),
        "a bare engine is not ready"
    );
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

#[test]
fn staleness_keeps_ageing_while_the_feed_stays_silent() {
    let engine = engine();
    let origin = now_millis() - 60_000;
    let coverage = Coverage {
        activity: Staleness {
            oldest_at_us: Some(2_000_000),
            missing: 0,
            tracked: 46,
        },
        ..Coverage::default()
    };

    engine.feed_connected();
    engine.feed_frame(64, coverage, &[], None, origin);

    let mut snapshot = engine.snapshot();
    let first = snapshot
        .feed
        .market_data
        .activity
        .age_ms
        .expect("an observation was recorded");
    assert!(
        first >= 58_000,
        "the observation was two seconds into a connection that started a minute ago, so it is \
         already fifty-eight seconds old: {first}"
    );

    engine.derive_into(&mut snapshot, origin + 2_000 + 75_000);

    assert_eq!(
        snapshot.feed.market_data.activity.age_ms,
        Some(75_000),
        "the age is taken from the stored timestamp every time a snapshot is published, so a \
         heartbeat with no new frame still advances it"
    );
}

#[test]
fn a_new_connection_says_how_many_instruments_it_is_waiting_on() {
    let engine = engine();
    let coverage = Coverage {
        activity: Staleness {
            oldest_at_us: None,
            missing: 46,
            tracked: 46,
        },
        books: Staleness {
            oldest_at_us: None,
            missing: 44,
            tracked: 44,
        },
        ..Coverage::default()
    };

    engine.feed_generation(7, coverage, now_millis());

    let market = engine.snapshot().feed.market_data;
    assert_eq!(market.generation, 7);
    assert_eq!(
        market.activity.age_ms, None,
        "no instrument has reported, so there is no age to show"
    );
    assert_eq!(
        market.activity.missing, 46,
        "the count of instruments still owed is published at the generation boundary rather \
         than waiting for a first frame to carry it"
    );
    assert_eq!(market.activity.tracked, 46);
    assert_eq!(market.books.missing, 44);
    assert_eq!(
        market.spot_quotes.tracked, 0,
        "an empty tracked count is how an empty universe reads, and it is not the same as a \
         populated one with everything missing"
    );
}

#[test]
fn a_reconnect_drops_the_previous_connections_ages_at_once() {
    let engine = engine();
    let origin = now_millis() - 60_000;

    engine.feed_connected();
    engine.feed_frame(
        64,
        Coverage {
            activity: Staleness {
                oldest_at_us: Some(2_000_000),
                missing: 0,
                tracked: 46,
            },
            ..Coverage::default()
        },
        &[],
        None,
        origin,
    );
    assert!(engine.snapshot().feed.market_data.activity.age_ms.is_some());

    engine.feed_generation(
        2,
        Coverage {
            activity: Staleness {
                oldest_at_us: None,
                missing: 46,
                tracked: 46,
            },
            ..Coverage::default()
        },
        now_millis(),
    );

    let market = engine.snapshot().feed.market_data;
    assert_eq!(
        market.activity.age_ms, None,
        "an age that grows on its own would keep climbing for a dead connection unless the \
         generation boundary clears it"
    );
    assert_eq!(market.activity.missing, 46);
}

#[test]
fn the_oldest_spot_is_the_rest_stores_age_on_the_feed_and_the_selector() {
    use crate::dhan::instruments::segments::ExchangeSegment;
    use crate::dhan::instruments::subscription::Subscription;
    use crate::server::state::runtime::Node;

    let engine = engine();
    let spots: Vec<Subscription> = ["13", "25"]
        .into_iter()
        .map(|id| Subscription {
            segment: ExchangeSegment::IdxI,
            security_id: id.to_owned(),
        })
        .collect();
    let desk = engine.spot_desk();
    desk.carry(spots.clone());
    let arrived_ms = now_millis() - 4_000;
    desk.absorb(
        &std::collections::BTreeMap::from([(spots[0].clone(), 2_450_000_000)]),
        tokio::time::Instant::now(),
        arrived_ms,
    );

    let mut snapshot = engine.snapshot();
    engine.derive_into(&mut snapshot, arrived_ms + 9_000);

    let spot_quotes = snapshot.feed.market_data.spot_quotes;
    assert_eq!(
        spot_quotes.age_ms,
        Some(9_000),
        "the main feed carries no spot, so the age shown is the REST price's, ageing until the \
         next carry"
    );
    assert_eq!((spot_quotes.missing, spot_quotes.tracked), (1, 2));
    let selector = snapshot
        .runtime
        .nodes
        .iter()
        .find(|node| node.node == Node::Selector)
        .expect("the flow has a selector node");
    assert!(
        selector
            .facts
            .contains(&("oldest spot", "9000 ms".to_owned())),
        "the selector shows the age of the spots it centres on: {:?}",
        selector.facts
    );
}

#[test]
fn a_cycle_that_never_opened_the_feed_is_not_counted_as_a_disconnect() {
    let state = engine();
    state.feed_not_started("no subscribable universe was built for 2026-09-30");
    let snapshot = state.snapshot();
    assert_eq!(
        snapshot.feed.disconnects, 0,
        "five of these must not read as a feed that keeps disconnecting"
    );
    assert_eq!(snapshot.feed.lost_at_ms, None);
    assert!(!snapshot.feed.connected);
    assert!(snapshot.detail.contains("no subscribable universe"));

    state.feed_disconnected("the Dhan feed socket failed");
    assert_eq!(state.snapshot().feed.disconnects, 1);
}
