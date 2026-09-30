use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::dhan::depth_packets::{DEEP_LEVELS, DeepFrame, DeepLevels, DeepPacket, DeepSide};
use crate::dhan::depth_waiting::{Taken, Waiting};
use crate::dhan::feed_packets::DepthSide;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::market_data::state::tests::{fixture, nifty_call};

const SECOND: i64 = 1_790_000_000;

fn levels(from_units: i64, step_units: i64) -> DeepLevels {
    std::array::from_fn(|at| DepthSide {
        price_units: Some(from_units + step_units * at as i64),
        quantity: 75 * (at as u32 + 1),
        orders: 1,
    })
}

fn frame(security_id: i32, side: DeepSide, levels: DeepLevels) -> DeepFrame {
    DeepFrame {
        packets: vec![DeepPacket {
            segment: ExchangeSegment::NseFno,
            security_id,
            side,
            levels,
        }],
        ..DeepFrame::default()
    }
}

fn arrived(frames: &[(DeepFrame, Instant)]) -> Taken {
    let waiting = Waiting::default();
    for (frame, at) in frames {
        waiting.offer(frame.clone(), *at);
    }
    waiting.take()
}

fn one(security_id: i32, side: DeepSide, levels: DeepLevels, at: Instant) -> Taken {
    arrived(&[(frame(security_id, side, levels), at)])
}

fn watched(ids: &[i32]) -> BTreeSet<(ExchangeSegment, i32)> {
    ids.iter()
        .map(|id| (ExchangeSegment::NseFno, *id))
        .collect()
}

fn captured(state: &mut crate::market_data::MarketState, now: Instant) -> EvaluationSnapshot {
    let mut buffer = EvaluationSnapshot::empty();
    state.capture_into(&mut buffer, 20_000, now);
    buffer
}

#[test]
fn a_watched_contract_keeps_twenty_levels_apart_from_its_five_level_book() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));
    let now = Instant::now();

    built.state.apply_deep(
        one(
            target,
            DeepSide::Bid,
            levels(10_200_000, -5_000),
            now - Duration::from_millis(11),
        ),
        SECOND,
    );
    built.state.apply_deep(
        one(
            target,
            DeepSide::Ask,
            levels(10_250_000, 5_000),
            now - Duration::from_millis(10),
        ),
        SECOND,
    );
    let snapshot = captured(&mut built.state, now);

    let at = snapshot
        .contracts
        .iter()
        .position(|contract| contract.security_id == target)
        .expect("the target is in the snapshot");
    let deep = snapshot
        .deep_book(at)
        .expect("the watched contract has a 20-level book");
    assert!(deep.live);
    assert_eq!(deep.bids[DEEP_LEVELS - 1].price_units, Some(10_105_000));
    assert_eq!(deep.asks[0].price_units, Some(10_250_000));
    assert_eq!(
        deep.age_us,
        Some(11_000),
        "the older side dates the book, measured from when the packet arrived"
    );
    assert!(
        !snapshot.contracts[at].depth[0].bid.is_available(),
        "the 5-level book is the main feed's alone; a 20-level packet must not write into it"
    );
}

#[test]
fn a_packet_for_a_contract_not_watched_is_counted_and_stored_nowhere() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);

    let applied = built.state.apply_deep(
        one(
            target,
            DeepSide::Bid,
            levels(10_200_000, -5_000),
            Instant::now(),
        ),
        SECOND,
    );

    assert_eq!(applied.routed, 0);
    assert_eq!(built.state.coverage().deep_unrouted, 1);
    assert!(captured(&mut built.state, Instant::now()).deep.is_empty());
}

#[test]
fn a_contract_dropped_from_the_watch_loses_its_book() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let kept = nifty_call(&built.state, 25_100);
    let dropped = nifty_call(&built.state, 25_200);
    built.state.watch_deep(&watched(&[kept, dropped]));
    for id in [kept, dropped] {
        built.state.apply_deep(
            one(
                id,
                DeepSide::Bid,
                levels(10_200_000, -5_000),
                Instant::now(),
            ),
            SECOND,
        );
    }

    built.state.watch_deep(&watched(&[kept]));
    let snapshot = captured(&mut built.state, Instant::now());

    assert_eq!(snapshot.deep.len(), 1);
    assert_eq!(snapshot.deep[0].security_id, kept);
    assert_eq!(built.state.coverage().deep_books, 1);
}

#[test]
fn a_book_with_one_side_is_not_live_and_a_main_feed_reconnect_leaves_a_live_one_live() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));
    built.state.apply_deep(
        one(
            target,
            DeepSide::Bid,
            levels(10_200_000, -5_000),
            Instant::now(),
        ),
        SECOND,
    );

    assert!(
        !captured(&mut built.state, Instant::now()).deep[0].live,
        "no ask has arrived yet"
    );

    built.state.apply_deep(
        one(
            target,
            DeepSide::Ask,
            levels(10_250_000, 5_000),
            Instant::now(),
        ),
        SECOND,
    );
    assert!(captured(&mut built.state, Instant::now()).deep[0].live);

    built.state.begin_generation();
    assert!(
        captured(&mut built.state, Instant::now()).deep[0].live,
        "a 20-level book's liveness follows its own depth socket, not the main feed's generation: \
         keeping open boxes' books through a feed recovery is what FEED-14 is for"
    );
}

#[test]
fn a_depth_sockets_own_reconnect_makes_its_contracts_books_not_live_again() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));
    for side in [DeepSide::Bid, DeepSide::Ask] {
        built.state.apply_deep(
            one(target, side, levels(10_200_000, -5_000), Instant::now()),
            SECOND,
        );
    }
    assert!(captured(&mut built.state, Instant::now()).deep[0].live);

    built.state.watch_deep(&watched(&[]));
    built.state.watch_deep(&watched(&[target]));

    assert!(
        captured(&mut built.state, Instant::now()).deep.is_empty(),
        "the socket carrying it dropped, so its book is gone until both sides arrive again"
    );
    built.state.apply_deep(
        one(
            target,
            DeepSide::Bid,
            levels(10_200_000, -5_000),
            Instant::now(),
        ),
        SECOND,
    );
    assert!(
        !captured(&mut built.state, Instant::now()).deep[0].live,
        "one side back is not a book"
    );
}

#[test]
fn the_newest_side_of_a_gap_is_the_one_the_book_takes() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));
    let now = Instant::now();
    let gap_began = now - Duration::from_secs(3);

    built.state.apply_deep(
        arrived(&[
            (
                frame(target, DeepSide::Bid, levels(10_100_000, -5_000)),
                gap_began,
            ),
            (
                frame(target, DeepSide::Ask, levels(10_150_000, 5_000)),
                gap_began,
            ),
            (
                frame(target, DeepSide::Bid, levels(10_200_000, -5_000)),
                now,
            ),
        ]),
        SECOND,
    );

    let snapshot = captured(&mut built.state, now);
    assert_eq!(
        snapshot.deep[0].bids[0].price_units,
        Some(10_200_000),
        "the frame loop was away, so it applies the newest bid side, not the oldest of the gap"
    );
    assert_eq!(
        snapshot.deep[0].age_us,
        Some(3_000_000),
        "the ask side arrived three seconds ago and dates the book: a packet carries the time it \
         arrived, not the time the loop got to it"
    );
    assert_eq!(built.state.coverage().deep_superseded, 1);
}

fn nse(security_id: i32) -> [(ExchangeSegment, i32); 1] {
    [(ExchangeSegment::NseFno, security_id)]
}

#[test]
fn the_first_book_is_timed_from_the_contracts_own_subscribe_to_its_second_side() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let early = nifty_call(&built.state, 25_200);
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[early, target]));
    let now = Instant::now();
    let waiting = Waiting::default();
    waiting.subscribed(nse(early), now - Duration::from_secs(6));
    let asked = now - Duration::from_secs(1);
    waiting.subscribed(nse(target), asked);
    waiting.offer(
        frame(target, DeepSide::Bid, levels(10_200_000, -5_000)),
        asked + Duration::from_millis(100),
    );
    waiting.offer(
        frame(target, DeepSide::Ask, levels(10_250_000, 5_000)),
        asked + Duration::from_millis(300),
    );

    let applied = built.state.apply_deep(waiting.take(), SECOND);

    assert_eq!(
        applied.first_books,
        vec![300_000],
        "from the target's own subscribe to its second side; the socket opened five seconds \
         earlier with another contract, and that is not how long the target waited"
    );
}

#[test]
fn a_contract_subscribed_again_is_timed_from_the_latest_subscribe() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));
    let now = Instant::now();
    let waiting = Waiting::default();
    waiting.subscribed(nse(target), now - Duration::from_secs(10));
    built.state.apply_deep(waiting.take(), SECOND);
    built.state.watch_deep(&watched(&[]));
    built.state.watch_deep(&watched(&[target]));

    let again = now - Duration::from_millis(500);
    waiting.subscribed(nse(target), again);
    waiting.offer(
        frame(target, DeepSide::Bid, levels(10_200_000, -5_000)),
        again + Duration::from_millis(50),
    );
    waiting.offer(
        frame(target, DeepSide::Ask, levels(10_250_000, 5_000)),
        again + Duration::from_millis(200),
    );
    let applied = built.state.apply_deep(waiting.take(), SECOND);

    assert_eq!(
        applied.first_books,
        vec![200_000],
        "its socket dropped before any book and subscribed it again; the wait is from that \
         subscribe, not the one ten seconds before"
    );
}

#[test]
fn a_contract_is_counted_once_a_second_however_many_sides_arrive() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let first = nifty_call(&built.state, 25_100);
    let second = nifty_call(&built.state, 25_200);
    built.state.watch_deep(&watched(&[first, second]));
    let now = Instant::now();

    let applied = built.state.apply_deep(
        arrived(&[
            (frame(first, DeepSide::Bid, levels(10_200_000, -5_000)), now),
            (frame(first, DeepSide::Ask, levels(10_250_000, 5_000)), now),
            (frame(second, DeepSide::Bid, levels(9_200_000, -5_000)), now),
        ]),
        SECOND,
    );
    assert_eq!((applied.routed, applied.fresh), (3, 2));

    let again = built.state.apply_deep(
        one(first, DeepSide::Ask, levels(10_300_000, 5_000), now),
        SECOND,
    );
    assert_eq!(
        again.fresh, 0,
        "the first contract was counted in this second already"
    );
    let next = built.state.apply_deep(
        one(first, DeepSide::Bid, levels(10_250_000, -5_000), now),
        SECOND + 1,
    );
    assert_eq!(next.fresh, 1);
}
