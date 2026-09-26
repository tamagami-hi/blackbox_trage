use super::*;
use crate::box_arbitrage::execution::support::{QUANTITY, leg_intent};
use crate::common::depth::Side;
use crate::common::money::Money;

fn dispatched_leg() -> LegRecord {
    let mut leg = LegRecord::planned(leg_intent(0, Side::Buy, 351, QUANTITY));
    leg.dispatch(10, "corr-0")
        .expect("the first dispatch lands");
    leg
}

#[test]
fn a_duplicate_fill_id_does_not_count_twice() {
    let mut leg = dispatched_leg();
    assert!(leg.fill("f1", 35_000_000, 60).expect("the fill lands"));
    assert!(
        !leg.fill("f1", 35_000_000, 60)
            .expect("the repeat is ignored")
    );
    assert_eq!(leg.filled_units, 60);
    assert_eq!(leg.turnover, Money::from_rupees(21_000));
}

#[test]
fn a_fill_beyond_the_requested_quantity_is_refused() {
    let mut leg = dispatched_leg();
    leg.fill("f1", 35_000_000, 60).expect("the fill lands");
    let fault = leg
        .fill("f2", 35_000_000, 60)
        .expect_err("the overfill is refused");
    assert_eq!(
        fault,
        LegFault::Overfilled {
            requested: 100,
            attempted: 120
        }
    );
    assert_eq!(leg.filled_units, 60);
}

#[test]
fn a_fill_before_dispatch_is_refused() {
    let mut leg = LegRecord::planned(leg_intent(0, Side::Buy, 351, QUANTITY));
    assert!(matches!(
        leg.fill("f1", 35_000_000, 10),
        Err(LegFault::Contradiction(_))
    ));
    assert_eq!(leg.filled_units, 0);
}

#[test]
fn a_cancelled_leg_keeps_the_fills_it_already_had() {
    let mut leg = dispatched_leg();
    leg.fill("f1", 35_000_000, 30).expect("the fill lands");
    leg.cancel();
    assert_eq!(leg.status(), LegStatus::Cancelled);
    assert_eq!(leg.filled_units, 30);
    assert_eq!(leg.remaining_units(), 70);
}

#[test]
fn a_fill_arriving_after_a_cancel_still_completes_the_leg() {
    let mut leg = dispatched_leg();
    leg.fill("f1", 35_000_000, 30).expect("the fill lands");
    leg.cancel();
    leg.fill("f2", 35_000_000, 70).expect("the late fill lands");
    assert_eq!(leg.status(), LegStatus::Filled);
    assert_eq!(leg.filled_units, 100);
    assert_eq!(leg.remaining_units(), 0);
}

#[test]
fn an_acknowledgement_arriving_after_the_fill_does_not_roll_the_status_back() {
    let mut leg = dispatched_leg();
    leg.fill("f1", 35_000_000, 100).expect("the fill lands");
    assert_eq!(leg.status(), LegStatus::Filled);
    leg.acknowledge(20, "broker-1")
        .expect("a late acknowledgement is accepted");
    assert_eq!(leg.status(), LegStatus::Filled);
}

#[test]
fn a_repeated_dispatch_under_the_same_correlation_is_not_a_second_dispatch() {
    let mut leg = dispatched_leg();
    assert!(!leg.dispatch(11, "corr-0").expect("the repeat is accepted"));
    assert_eq!(leg.dispatched_at_ms, Some(10));
    assert!(matches!(
        leg.dispatch(12, "corr-9"),
        Err(LegFault::Contradiction(_))
    ));
}

#[test]
fn an_acknowledgement_before_a_dispatch_is_refused() {
    let mut leg = LegRecord::planned(leg_intent(0, Side::Buy, 351, QUANTITY));
    assert!(matches!(
        leg.acknowledge(10, "broker-1"),
        Err(LegFault::Contradiction(_))
    ));
}
