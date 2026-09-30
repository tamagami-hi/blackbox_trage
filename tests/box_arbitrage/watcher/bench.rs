use super::*;

use crate::box_arbitrage::watcher::support::{nothing_live, primed_admission};

#[test]
fn the_synthetic_universe_matches_the_real_subscribed_shape() {
    let (snapshot, spots) = synthetic_universe();

    assert_eq!(snapshot.underlyings.len(), UNDERLYINGS);
    assert_eq!(
        snapshot.contracts.len(),
        UNDERLYINGS * SUBSCRIBED_STRIKES * 2,
        "215 underlyings across an eleven strike window is the 4,730 legs the feed subscribes"
    );
    assert_eq!(snapshot.contracts.len(), 4_730);
    for underlying in &snapshot.underlyings {
        assert_eq!(underlying.strikes.len(), SUBSCRIBED_STRIKES);
        assert!(
            spots.price_of(underlying.spot).is_some(),
            "every synthetic underlying has a REST spot to centre on"
        );
    }
}

#[test]
fn the_benchmark_scan_prices_both_arms_and_reports_rather_than_asserting_a_target() {
    let (snapshot, spots) = synthetic_universe();
    let config = bench_config();
    let mut selector = Selector::new(Some(ScanBand::Three));
    assert!(selector.reconcile(&snapshot, &spots));
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let mut admission = primed_admission(&snapshot, plan, &config);

    let outcome = evaluate(
        &snapshot,
        plan,
        &config,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        0,
    );

    assert_eq!(
        selector.summary().stats.pairs,
        UNDERLYINGS * 21,
        "seven scanned strikes give twenty one pairs per underlying"
    );
    assert_eq!(
        outcome.depth.evaluated,
        UNDERLYINGS * 21 * 2,
        "both directions are priced for every pair"
    );
    assert_eq!(outcome.touch.evaluated, outcome.depth.evaluated);
}

#[test]
fn a_five_level_book_carries_a_descending_bid_and_an_ascending_ask() {
    let depth = five_level(600, 601);

    let mut previous_bid = i64::MAX;
    let mut previous_ask = i64::MIN;
    for level in &depth {
        let bid = level.bid.price_units.expect("present");
        let ask = level.ask.price_units.expect("present");
        assert!(bid <= previous_bid);
        assert!(ask >= previous_ask);
        previous_bid = bid;
        previous_ask = ask;
    }
    assert_eq!(depth[0].bid.quantity, LEVEL_QUANTITY);
}
