use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::*;
use crate::dhan::depth_packets::DEEP_LEVELS;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::subscription::Subscription;
use crate::market_data::deep::DeepQuote;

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
    engine.depth_connected(1, 160_000, true);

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

fn built_at(engine: &EngineState, now_ms: i64) -> DepthFeedView {
    let mut snapshot = engine.sender.borrow().clone();
    engine.derive_into(&mut snapshot, now_ms);
    snapshot.feed.depth
}

fn heard(engine: &EngineState, slot: usize, at_ms: i64) {
    engine.depth_frame(
        slot,
        &DepthFrame {
            bytes: 666,
            packets: 1,
            gap_us: None,
            decode_us: 7,
            at_ms,
        },
    );
}

#[test]
fn the_frame_age_grows_while_a_socket_is_silent_and_resets_on_a_frame() {
    let engine = EngineState::new();
    let at = now_millis();
    heard(&engine, 1, at);

    assert_eq!(
        built_at(&engine, at + 5_000).connections[1].frame_age_ms,
        Some(5_000)
    );
    assert_eq!(
        built_at(&engine, at + 9_000).connections[1].frame_age_ms,
        Some(9_000),
        "nothing arrived, so the age keeps growing"
    );
    heard(&engine, 1, at + 9_000);
    assert_eq!(
        built_at(&engine, at + 9_000).connections[1].frame_age_ms,
        Some(0)
    );
    assert_eq!(
        built_at(&engine, at + 9_000).connections[0].frame_age_ms,
        None,
        "a socket that has sent nothing has no frame to age"
    );
}

#[test]
fn a_socket_carrying_contracts_silent_past_forty_seconds_reads_quiet_and_stays_open() {
    let engine = EngineState::new();
    engine.depth_planned(12, &vec![slot(0..12), BTreeSet::new()], 3);
    engine.depth_connected(0, 180_000, true);
    engine.depth_connected(1, 170_000, false);
    let connected = now_millis();

    let still = built_at(&engine, connected + 30_000);
    assert!(
        !still.connections[0].quiet,
        "30 s of silence is inside the limit"
    );
    let silent = built_at(&engine, connected + 41_000);
    assert!(
        silent.connections[0].quiet,
        "open, carrying 12 contracts, and nothing heard for 41 s"
    );
    assert!(
        !silent.connections[1].quiet,
        "an empty base socket has nothing to say, so its silence is not quiet"
    );
    assert!(silent.connections[0].open);
    assert_eq!(silent.connections[0].connects, 1);

    heard(&engine, 0, connected + 41_000);
    assert!(!built_at(&engine, connected + 60_000).connections[0].quiet);
}

#[test]
fn books_live_counts_only_books_with_both_sides_and_ages_the_oldest_to_now() {
    let engine = EngineState::new();
    engine.feed_frame(
        64,
        crate::market_data::Coverage {
            deep_books: 5,
            ..crate::market_data::Coverage::default()
        },
        &[],
        None,
        0,
    );
    let book = |live: bool, age_us: Option<u64>| DeepQuote {
        at: 0,
        security_id: 51_382,
        bids: [crate::dhan::feed_packets::DepthSide::default(); DEEP_LEVELS],
        asks: [crate::dhan::feed_packets::DepthSide::default(); DEEP_LEVELS],
        live,
        revision: 1,
        age_us,
    };
    let since = Instant::now() - Duration::from_secs(2);
    let (_published, snapshots) = watch::channel(Arc::new(EvaluationSnapshot {
        captured_us: 1_500_000,
        deep: vec![
            book(true, Some(11_000)),
            book(true, Some(3_000_000)),
            book(false, None),
        ],
        ..EvaluationSnapshot::empty()
    }));
    engine.follow_snapshots(snapshots, since);

    let depth = engine.snapshot().feed.depth;
    assert_eq!(depth.books_live, 2, "a book with one side is not a book");
    assert_eq!(depth.books_waiting, 3, "five watched, two live");
    let oldest = depth.oldest_book_age_ms.expect("two live books");
    assert!(
        (3_500..3_600).contains(&oldest),
        "the oldest book was 3 s old when captured half a second ago, so it is 3.5 s old now: \
         {oldest} ms"
    );
}
