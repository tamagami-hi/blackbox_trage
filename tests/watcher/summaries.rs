use super::*;

use crate::strategy::depth::Side;
use crate::strategy::fees::{DHAN_NSE_OPTIONS, LegCharges};
use crate::strategy::money::Quantity;
use crate::watcher::support::{LOT, box_ladder, snapshot_with};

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
    );
    let bundle = summary.bundle.expect("the strike prices");
    let sides = summary.sides.expect("the sides are kept");

    assert_eq!(
        bundle.a_debit,
        sides[CALL_BUY]
            .turnover
            .sub(sides[PUT_SELL].turnover)
            .expect("sums"),
        "A is buy the call and sell the put at this strike"
    );
    assert_eq!(
        bundle.b_debit,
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
    );
    let bundle = summary.bundle.expect("prices");
    let sides = summary.sides.expect("sides");

    let charge = |at: usize, side: Side| {
        LegCharges::of(&DHAN_NSE_OPTIONS, side, sides[at].turnover)
            .expect("prices")
            .total
    };

    assert_eq!(
        bundle.a_entry_charges,
        charge(CALL_BUY, Side::Buy)
            .add(charge(PUT_SELL, Side::Sell))
            .expect("sums")
    );
    assert_eq!(
        bundle.a_exit_charges,
        charge(CALL_BUY, Side::Sell)
            .add(charge(PUT_SELL, Side::Buy))
            .expect("sums"),
        "the exit estimate reverses the sides at the same prices"
    );
    assert_ne!(
        bundle.a_entry_charges, bundle.a_exit_charges,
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
    );

    assert!(summary.bundle.is_none());
    assert!(summary.sides.is_none());
    assert_eq!(summary.strike_units, slot.strike_units);
}

#[test]
fn the_arm_labels_are_the_names_the_console_shows() {
    assert_eq!(Arm::TouchOnly.label(), "touch_only");
    assert_eq!(Arm::DepthAware.label(), "depth_aware");
}
