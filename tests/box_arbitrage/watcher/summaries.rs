use super::*;

use crate::box_arbitrage::watcher::support::{LOT, box_ladder, snapshot_with};
use crate::common::depth::Side;
use crate::common::fees::{DHAN_NSE_OPTIONS, LegCharges};
use crate::common::money::Quantity;

#[test]
fn the_a_and_b_bundles_are_strike_local_and_direction_free() {
    let snapshot = snapshot_with(3, 200, &box_ladder);
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let slot = snapshot.underlyings[0].strikes[0];

    let summary = summarise(
        &snapshot,
        slot,
        Arm::DepthAware,
        quantity,
        &DHAN_NSE_OPTIONS,
        0,
    );
    let bundle = summary.bundle.expect("the strike prices");
    let sides = summary
        .sides
        .map(|side| side.expect("every side prices on a deep book"));

    assert_eq!(
        bundle.a.expect("A prices").debit,
        sides[CALL_BUY]
            .turnover
            .sub(sides[PUT_SELL].turnover)
            .expect("sums"),
        "A is buy the call and sell the put at this strike"
    );
    assert_eq!(
        bundle.b.expect("B prices").debit,
        sides[PUT_BUY]
            .turnover
            .sub(sides[CALL_SELL].turnover)
            .expect("sums"),
        "B is buy the put and sell the call at this strike"
    );
}

#[test]
fn the_folded_charges_equal_the_four_per_leg_charges_they_replace() {
    let snapshot = snapshot_with(3, 200, &box_ladder);
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let slot = snapshot.underlyings[0].strikes[1];

    let summary = summarise(
        &snapshot,
        slot,
        Arm::DepthAware,
        quantity,
        &DHAN_NSE_OPTIONS,
        0,
    );
    let bundle = summary.bundle.expect("prices");
    let sides = summary
        .sides
        .map(|side| side.expect("every side prices on a deep book"));
    let a = bundle.a.expect("A prices");

    let charge = |at: usize, side: Side| {
        LegCharges::of(&DHAN_NSE_OPTIONS, side, sides[at].turnover)
            .expect("prices")
            .total
    };

    assert_eq!(
        a.entry_charges,
        charge(CALL_BUY, Side::Buy)
            .add(charge(PUT_SELL, Side::Sell))
            .expect("sums")
    );
    assert_eq!(
        a.exit_charges,
        charge(CALL_BUY, Side::Sell)
            .add(charge(PUT_SELL, Side::Buy))
            .expect("sums"),
        "the exit estimate reverses the sides at the same prices"
    );
    assert_ne!(
        a.entry_charges, a.exit_charges,
        "reversing a side moves which premium attracts STT and stamp duty"
    );
}

#[test]
fn a_book_outside_the_live_generation_yields_no_bundle() {
    let mut snapshot = snapshot_with(3, 200, &box_ladder);
    snapshot.contracts[0].book_live = false;
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let slot = snapshot.underlyings[0].strikes[0];

    let summary = summarise(
        &snapshot,
        slot,
        Arm::DepthAware,
        quantity,
        &DHAN_NSE_OPTIONS,
        0,
    );

    assert!(summary.bundle.is_none());
    assert!(summary.sides.iter().all(Option::is_none));
    assert_eq!(summary.strike_units, slot.strike_units);
}

#[test]
fn the_arm_labels_are_the_names_the_console_shows() {
    assert_eq!(Arm::TouchOnly.label(), "touch_only");
    assert_eq!(Arm::DepthAware.label(), "depth_aware");
}

#[test]
fn a_side_too_thin_to_fill_withdraws_only_the_half_that_trades_it() {
    let mut snapshot = snapshot_with(3, 200, &box_ladder);
    let slot = snapshot.underlyings[0].strikes[1];
    for level in &mut snapshot.contracts[slot.call].depth {
        level.bid.quantity = 1;
    }
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");

    let summary = summarise(
        &snapshot,
        slot,
        Arm::DepthAware,
        quantity,
        &DHAN_NSE_OPTIONS,
        0,
    );
    let bundle = summary.bundle.expect("half of the strike still prices");

    assert!(summary.sides[CALL_SELL].is_none());
    assert!(
        bundle.a.is_some(),
        "A buys the call and sells the put, and neither is thin"
    );
    assert!(
        bundle.b.is_none(),
        "B sells the thin call, so it cannot price"
    );
}

#[test]
fn a_quantity_over_the_freeze_limit_is_unpriced_because_no_order_is_sliced() {
    let mut snapshot = snapshot_with(3, 200, &box_ladder);
    let slot = snapshot.underlyings[0].strikes[0];
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let price = |snapshot: &crate::market_data::snapshot::EvaluationSnapshot| {
        summarise(
            snapshot,
            slot,
            Arm::DepthAware,
            quantity,
            &DHAN_NSE_OPTIONS,
            0,
        )
    };
    assert!(
        price(&snapshot).bundle.is_some(),
        "the fixture prices at one lot"
    );

    snapshot.contracts[slot.put].terms.freeze_quantity = LOT;
    assert!(
        price(&snapshot).bundle.is_some(),
        "a quantity equal to the freeze limit is one order"
    );
    snapshot.contracts[slot.put].terms.freeze_quantity = LOT - 1;
    assert!(
        price(&snapshot).bundle.is_none(),
        "the exchange refuses one order past its freeze limit, so the box is never proposed"
    );
}

#[test]
fn a_book_that_fits_only_without_the_pad_is_unpriced_and_counted_thinned() {
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let price = |per_level: u32, pad: u32| {
        let snapshot = snapshot_with(3, per_level, &box_ladder);
        let slot = snapshot.underlyings[0].strikes[0];
        summarise(
            &snapshot,
            slot,
            Arm::DepthAware,
            quantity,
            &DHAN_NSE_OPTIONS,
            pad,
        )
    };

    let exact = price(LOT / 5, 0);
    assert!(
        exact.bundle.is_some() && !exact.thinned,
        "five levels of ten fill fifty"
    );
    let padded = price(LOT / 5, 10);
    assert!(
        padded.bundle.is_none() && padded.thinned,
        "less 10% each level holds nine, and forty-five cannot fill fifty"
    );
    let deeper = price(LOT / 5 + 2, 10);
    assert!(
        deeper.bundle.is_some() && !deeper.thinned,
        "twelve less 10% is ten, so the padded book fills again"
    );
    let touch = summarise(
        &snapshot_with(3, LOT / 5, &box_ladder),
        snapshot_with(3, LOT / 5, &box_ladder).underlyings[0].strikes[0],
        Arm::TouchOnly,
        quantity,
        &DHAN_NSE_OPTIONS,
        10,
    );
    assert!(
        !touch.thinned,
        "the touch arm ignores size, so the pad cannot thin it"
    );
}
