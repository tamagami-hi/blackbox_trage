use super::*;

use std::sync::Arc;

use crate::box_arbitrage::margin::budget::{Ledger, effective};
use crate::box_arbitrage::margin::table::{BoxKey, Entry, MarginTable};
use crate::box_arbitrage::strategy::box_math::Direction;
use crate::control::profiles::ProductKind;
use crate::control::profiles::{MarginSettings, MarginSource};

fn key(seed: i32) -> BoxKey {
    BoxKey {
        symbol: Arc::from(format!("SYM{seed}").as_str()),
        expiry: Arc::from("2026-09-30"),
        lower_strike_units: 2_400_000_000,
        upper_strike_units: 2_405_000_000,
        direction: Direction::Long,
        product: ProductKind::Margin,
    }
}

const QUANTITY: u32 = 75;

fn read(table: &MarginTable) -> MarginRead<'_> {
    MarginRead {
        table,
        now_ms: 10,
        stale_ms: None,
        lots: 1,
        pad_percent: Some(100),
        held: &[],
        hold_ms: None,
    }
}

fn holding<'table>(
    table: &'table MarginTable,
    held: &'table [crate::box_arbitrage::execution::orders::MarginHeld],
    hold_ms: Option<i64>,
    now_ms: i64,
) -> MarginRead<'table> {
    MarginRead {
        held,
        hold_ms,
        now_ms,
        ..read(table)
    }
}

fn refused_at(
    exact_rupees: i64,
    quantity_units: u32,
    at_ms: i64,
) -> Vec<crate::box_arbitrage::execution::orders::MarginHeld> {
    vec![crate::box_arbitrage::execution::orders::MarginHeld {
        key: key(1),
        quantity_units,
        exact: Money::from_rupees(exact_rupees),
        at_ms,
    }]
}

fn budget_of(rupees: i64) -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: rupees * 100,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: false,
            decrease_with_realised_loss: false,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        Ledger::default(),
        None,
    )
}

fn known(table: &mut MarginTable, key: BoxKey, rupees: i64) {
    *table = table.recorded(
        key,
        Entry::Measured {
            per_lot: Money::from_rupees(rupees),
            observed_at_ms: 1,
        },
    );
}

#[test]
fn an_estimate_nobody_has_yet_is_pending_and_never_zero() {
    let table = MarginTable::default();
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(
        admit(&read(&table), &headroom, &key(1), QUANTITY),
        Err(Blocked::MarginPending)
    );
    assert!(
        !Blocked::MarginPending.stops_all_entries(),
        "a pending estimate blocks one candidate, not the whole pass"
    );
}

#[test]
fn a_failed_estimate_is_unknown_and_blocks_rather_than_reading_as_free() {
    let mut table = MarginTable::default();
    table = table.recorded(key(1), Entry::Failed { attempted_at_ms: 1 });
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(
        admit(&read(&table), &headroom, &key(1), QUANTITY),
        Err(Blocked::MarginUnknown)
    );
}

#[test]
fn a_known_estimate_inside_the_headroom_is_admitted() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 40_000);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(
        admit(&read(&table), &headroom, &key(1), QUANTITY),
        Ok(Money::from_rupees(40_000))
    );
}

#[test]
fn an_estimate_larger_than_the_headroom_blocks_that_box_and_only_that_box() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 140_000);
    known(&mut table, key(2), 40_000);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    let refused = admit(&read(&table), &headroom, &key(1), QUANTITY).expect_err("it does not fit");
    assert_eq!(refused, Blocked::InsufficientHeadroom);
    assert!(
        !refused.stops_all_entries(),
        "the operator reversed the plan's rule on 2026-09-24: a box that does not fit is skipped"
    );
    assert_eq!(
        admit(&read(&table), &headroom, &key(2), QUANTITY),
        Ok(Money::from_rupees(40_000)),
        "a smaller box after it still fits and is admitted"
    );
}

#[test]
fn a_reservation_for_an_emitted_proposal_reduces_what_the_next_one_may_take() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 60_000);
    known(&mut table, key(5), 60_000);
    let committed = Reservations::default();
    let mut headroom = Headroom::of(&budget_of(100_000), &committed);

    let first = admit(&read(&table), &headroom, &key(1), QUANTITY).expect("the first box fits");
    assert!(headroom.reserve_for_proposal(first));
    assert_eq!(headroom.reserved_this_pass(), Money::from_rupees(60_000));

    assert_eq!(
        admit(&read(&table), &headroom, &key(5), QUANTITY),
        Err(Blocked::InsufficientHeadroom),
        "a budget that fits one box must not fund two proposals in one pass"
    );
}

#[test]
fn a_pass_reservation_does_not_survive_into_the_next_evaluation() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 60_000);
    let budget = budget_of(100_000);
    let committed = Reservations::default();

    let mut spent = Headroom::of(&budget, &committed);
    let required = admit(&read(&table), &spent, &key(1), QUANTITY).expect("it fits");
    assert!(spent.reserve_for_proposal(required));
    assert_eq!(
        admit(&read(&table), &spent, &key(1), QUANTITY),
        Err(Blocked::InsufficientHeadroom)
    );

    let next_pass = Headroom::of(&budget, &committed);
    assert_eq!(next_pass.reserved_this_pass(), Money::ZERO);
    assert_eq!(
        admit(&read(&table), &next_pass, &key(1), QUANTITY),
        Ok(Money::from_rupees(60_000)),
        "a scan reservation is contention inside one pass, not a claim on the ledger"
    );
}

#[test]
fn an_empty_committed_ledger_leaves_the_whole_budget_available() {
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(committed.committed_total(), Some(Money::ZERO));
    assert_eq!(committed.len(), 0);
    assert_eq!(headroom.remaining(), Some(Money::from_rupees(100_000)));
}

#[test]
fn a_reservation_that_cannot_be_represented_fails_closed_rather_than_wrapping() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 1_000);
    let committed = Reservations::default();
    let mut headroom = Headroom::of(&budget_of(100_000), &committed);

    assert!(headroom.reserve_for_proposal(Money::from_units(i128::MAX)));
    assert!(
        !headroom.reserve_for_proposal(Money::from_units(i128::MAX)),
        "a second absurd reservation is refused, not wrapped"
    );
    assert_eq!(
        admit(&read(&table), &headroom, &key(1), QUANTITY),
        Err(Blocked::InsufficientHeadroom),
        "an absurd reservation leaves nothing admissible, and says so accurately"
    );
}

#[test]
fn an_overflowing_committed_ledger_reports_no_budget_rather_than_a_full_one() {
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);
    assert!(headroom.remaining().is_some());

    let unreadable = Headroom::of(&budget_of(100_000), &Reservations::default());
    assert_eq!(
        unreadable.remaining(),
        Some(Money::from_rupees(100_000)),
        "an empty ledger is zero committed, which is different from unreadable"
    );
}

#[test]
fn an_unknown_account_figure_leaves_no_authoritative_budget_and_stops_entries() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 1_000);
    let settings = MarginSettings {
        entered_budget_paise: 10_000_000,
        authoritative_source: MarginSource::AccountMargin,
        increase_with_realised_profit: false,
        decrease_with_realised_loss: false,
        refresh_seconds: 0,
        pad_percent: Some(100),
    };
    let budget = effective(&settings, Ledger::default(), None);
    let committed = Reservations::default();

    let refused = admit(
        &read(&table),
        &Headroom::of(&budget, &committed),
        &key(1),
        QUANTITY,
    )
    .expect_err("there is no figure to admit against");
    assert_eq!(refused, Blocked::NoAuthoritativeBudget);
    assert!(refused.stops_all_entries());
}

#[test]
fn every_block_reason_has_a_label_the_console_can_print() {
    for blocked in [
        Blocked::MarginUnknown,
        Blocked::MarginPending,
        Blocked::NoAuthoritativeBudget,
        Blocked::InsufficientHeadroom,
    ] {
        assert!(!blocked.label().is_empty());
    }
}

#[test]
fn a_one_lot_estimate_is_scaled_by_lots_and_padded_before_it_is_compared() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 40_000);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);
    let exact_fit = MarginRead {
        lots: 2,
        pad_percent: Some(125),
        ..read(&table)
    };
    assert_eq!(
        admit(&exact_fit, &headroom, &key(1), QUANTITY),
        Ok(Money::from_rupees(100_000)),
        "two lots at 40,000 padded 25% is exactly the budget, which fits"
    );
    let over = MarginRead {
        lots: 2,
        pad_percent: Some(126),
        ..read(&table)
    };
    assert_eq!(
        admit(&over, &headroom, &key(1), QUANTITY),
        Err(Blocked::InsufficientHeadroom),
        "one more percent of pad is 100,800, which does not"
    );
    let one_lot = MarginRead {
        lots: 1,
        pad_percent: Some(125),
        ..read(&table)
    };
    assert_eq!(
        admit(&one_lot, &headroom, &key(1), QUANTITY),
        Ok(Money::from_rupees(50_000))
    );
}

#[test]
fn a_stale_estimate_or_a_missing_pad_is_unknown_rather_than_the_last_number() {
    let mut table = MarginTable::default();
    known(&mut table, key(1), 40_000);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    let aged = MarginRead {
        now_ms: 1_000_000,
        stale_ms: Some(60_000),
        ..read(&table)
    };
    assert_eq!(
        admit(&aged, &headroom, &key(1), QUANTITY),
        Err(Blocked::MarginUnknown)
    );

    let unpadded = MarginRead {
        pad_percent: None,
        ..read(&table)
    };
    assert_eq!(
        admit(&unpadded, &headroom, &key(1), QUANTITY),
        Err(Blocked::MarginUnknown)
    );
}

#[test]
fn a_box_whose_measured_margin_is_over_the_headroom_is_blocked_before_it_is_priced() {
    let table = MarginTable::for_day(1).recorded(
        key(1),
        Entry::Measured {
            per_lot: Money::from_rupees(40_000),
            observed_at_ms: 1,
        },
    );
    let held = refused_at(261_029, QUANTITY, 5);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(216_691), &committed);

    assert_eq!(
        admit(&read(&table), &headroom, &key(1), QUANTITY),
        Ok(Money::from_rupees(40_000)),
        "on the table's estimate alone the box is admitted, which is how it was quoted 11 times"
    );
    assert_eq!(
        admit(
            &holding(&table, &held, None, 10),
            &headroom,
            &key(1),
            QUANTITY
        ),
        Err(Blocked::ExactAboveHeadroom),
        "the exact figure Dhan measured outranks the one-lot estimate and blocks the box"
    );
}

#[test]
fn a_held_figure_applies_only_to_the_box_and_quantity_it_was_measured_at() {
    let table = MarginTable::for_day(1)
        .recorded(
            key(1),
            Entry::Measured {
                per_lot: Money::from_rupees(40_000),
                observed_at_ms: 1,
            },
        )
        .recorded(
            key(2),
            Entry::Measured {
                per_lot: Money::from_rupees(40_000),
                observed_at_ms: 1,
            },
        );
    let held = refused_at(261_029, QUANTITY, 5);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(216_691), &committed);
    let reading = holding(&table, &held, None, 10);

    assert_eq!(
        admit(&reading, &headroom, &key(2), QUANTITY),
        Ok(Money::from_rupees(40_000)),
        "another box is untouched by this box's refusal"
    );
    assert_eq!(
        admit(&reading, &headroom, &key(1), QUANTITY + 25),
        Ok(Money::from_rupees(40_000)),
        "at another quantity the figure says nothing: it was measured for this many units"
    );
}

#[test]
fn a_held_figure_is_admitted_again_once_headroom_covers_it_and_when_it_expires() {
    let table = MarginTable::for_day(1).recorded(
        key(1),
        Entry::Measured {
            per_lot: Money::from_rupees(40_000),
            observed_at_ms: 1,
        },
    );
    let held = refused_at(261_029, QUANTITY, 5);
    let committed = Reservations::default();

    let roomy = Headroom::of(&budget_of(300_000), &committed);
    assert_eq!(
        admit(&holding(&table, &held, None, 10), &roomy, &key(1), QUANTITY),
        Ok(Money::from_rupees(261_029)),
        "with headroom for it the box goes in reserving the exact figure, not the estimate"
    );

    let tight = Headroom::of(&budget_of(216_691), &committed);
    assert_eq!(
        admit(
            &holding(&table, &held, Some(60_000), 60_004),
            &tight,
            &key(1),
            QUANTITY
        ),
        Err(Blocked::ExactAboveHeadroom),
        "one millisecond inside the refresh period the figure still holds"
    );
    assert_eq!(
        admit(
            &holding(&table, &held, Some(60_000), 60_005),
            &tight,
            &key(1),
            QUANTITY
        ),
        Ok(Money::from_rupees(40_000)),
        "after the refresh period it is measured afresh rather than assumed"
    );
}
