use std::collections::BTreeSet;

use crate::dhan::depth_packets::{DEEP_LEVELS, DeepFrame, DeepLevels, DeepPacket, DeepSide};
use crate::dhan::feed_packets::DepthSide;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::market_data::state::tests::{fixture, nifty_call};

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

fn watched(ids: &[i32]) -> BTreeSet<(ExchangeSegment, i32)> {
    ids.iter()
        .map(|id| (ExchangeSegment::NseFno, *id))
        .collect()
}

fn captured(state: &mut crate::market_data::MarketState) -> EvaluationSnapshot {
    let mut buffer = EvaluationSnapshot::empty();
    state.capture_into(&mut buffer, 20_000);
    buffer
}

#[test]
fn a_watched_contract_keeps_twenty_levels_apart_from_its_five_level_book() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));

    built.state.apply_deep(
        &frame(target, DeepSide::Bid, levels(10_200_000, -5_000)),
        10_000,
    );
    built.state.apply_deep(
        &frame(target, DeepSide::Ask, levels(10_250_000, 5_000)),
        11_000,
    );
    let snapshot = captured(&mut built.state);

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
        deep.observed_us,
        Some(10_000),
        "the older side dates the book"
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

    let routed = built.state.apply_deep(
        &frame(target, DeepSide::Bid, levels(10_200_000, -5_000)),
        10_000,
    );

    assert_eq!(routed, 0);
    assert_eq!(built.state.coverage().deep_unrouted, 1);
    assert!(captured(&mut built.state).deep.is_empty());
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
            &frame(id, DeepSide::Bid, levels(10_200_000, -5_000)),
            10_000,
        );
    }

    built.state.watch_deep(&watched(&[kept]));
    let snapshot = captured(&mut built.state);

    assert_eq!(snapshot.deep.len(), 1);
    assert_eq!(snapshot.deep[0].security_id, kept);
    assert_eq!(built.state.coverage().deep_books, 1);
}

#[test]
fn a_book_with_only_one_side_or_from_before_a_reconnect_is_not_live() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);
    built.state.watch_deep(&watched(&[target]));
    built.state.apply_deep(
        &frame(target, DeepSide::Bid, levels(10_200_000, -5_000)),
        10_000,
    );

    assert!(
        !captured(&mut built.state).deep[0].live,
        "no ask has arrived yet"
    );

    built.state.apply_deep(
        &frame(target, DeepSide::Ask, levels(10_250_000, 5_000)),
        11_000,
    );
    assert!(captured(&mut built.state).deep[0].live);

    built.state.begin_generation();
    assert!(
        !captured(&mut built.state).deep[0].live,
        "a main feed reconnect starts a new generation, so an older 20-level book is not live"
    );
}
