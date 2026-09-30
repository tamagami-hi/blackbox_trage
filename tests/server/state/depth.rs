use std::collections::BTreeSet;

use super::*;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::subscription::Subscription;

fn slot(ids: std::ops::Range<u32>) -> BTreeSet<Subscription> {
    ids.map(|id| Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: id.to_string(),
    })
    .collect()
}

#[test]
fn an_805_gives_up_one_depth_connection_and_never_goes_below_none() {
    let engine = EngineState::new();
    assert_eq!(engine.snapshot().feed.depth.ceiling, MAX_DEPTH_CONNECTIONS);

    for _ in 0..MAX_DEPTH_CONNECTIONS + 2 {
        engine.depth_shed(805);
    }

    assert_eq!(
        engine.snapshot().feed.depth.ceiling,
        0,
        "every 805 costs one depth connection, down to none, so the main feed is kept"
    );
    let view = engine.snapshot().feed.depth;
    assert_eq!(view.shed, (MAX_DEPTH_CONNECTIONS + 2) as u64);
    assert_eq!(view.last_shed_code, Some(805));
}

#[test]
fn the_plan_reports_what_was_wanted_and_what_each_connection_carries() {
    let engine = EngineState::new();

    engine.depth_planned(70, &vec![slot(0..50), slot(50..60), BTreeSet::new()], 3);

    let view = engine.snapshot().feed.depth;
    assert_eq!(view.wanted, 70);
    assert_eq!(view.placed, 60);
    assert_eq!(view.connections[0].instruments, 50);
    assert_eq!(view.connections[1].instruments, 10);
    assert_eq!(view.connections[2].instruments, 0);
}

#[test]
fn a_lost_connection_is_shown_closed_with_its_reason() {
    let engine = EngineState::new();
    engine.depth_connected(1);

    engine.depth_lost(1, "the depth socket ended".to_owned());

    let connection = &engine.snapshot().feed.depth.connections[1];
    assert!(!connection.open);
    assert_eq!(connection.connects, 1);
    assert_eq!(connection.losses, 1);
    assert_eq!(
        connection.last_error.as_deref(),
        Some("the depth socket ended")
    );
}
