use super::*;
use crate::box_arbitrage::strategy::fixtures::{
    priced_legs, reference_exit_policy, reference_position,
};
use crate::common::fees::DHAN_NSE_OPTIONS;

fn losing_exit() -> ([ClosingLeg; BOX_LEGS], OpenBox) {
    let legs = priced_legs();
    let mut position = reference_position();
    position.filled_debit = Money::from_rupees(500_000);
    let closing = plan_exit(&position, &legs, &DHAN_NSE_OPTIONS).expect("the book closes");
    (closing, position)
}

#[test]
fn a_manual_exit_goes_on_a_losing_box_where_no_merit_rule_would_fire() {
    let (closing, position) = losing_exit();
    let policy = reference_exit_policy();

    let unforced = evaluate_exit(&position, &closing, &policy, Forced::No).expect("it prices");
    assert!(
        unforced.net_pnl < Money::ZERO,
        "the fixture must be losing or this proves nothing: {:?}",
        unforced.net_pnl
    );
    assert_eq!(
        unforced.reason, None,
        "no merit rule closes a box at a loss"
    );

    let forced = evaluate_exit(&position, &closing, &policy, Forced::Manual).expect("it prices");
    assert_eq!(
        forced.reason,
        Some(ExitReason::Manual),
        "the operator's exit goes whatever the P&L"
    );
    assert_eq!(
        forced.net_pnl, unforced.net_pnl,
        "forcing changes no figure"
    );
}

#[test]
fn the_manual_reason_reads_as_manual_and_writes_as_snake_case() {
    assert_eq!(ExitReason::Manual.label(), "MANUAL");
    assert_eq!(
        serde_json::to_string(&ExitReason::Manual).expect("it encodes"),
        "\"manual\""
    );
    assert_eq!(
        serde_json::from_str::<ExitReason>("\"manual\"").expect("it decodes"),
        ExitReason::Manual
    );
    assert_eq!(
        serde_json::from_str::<ExitReason>("\"edge_converged\"").expect("it decodes"),
        ExitReason::EdgeConverged,
        "a journal written before this variant existed still reads"
    );
}
