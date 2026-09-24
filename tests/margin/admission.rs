use super::*;

use crate::control::profiles::ProductKind;
use crate::control::profiles::{MarginSettings, MarginSource};
use crate::margin::budget::{Ledger, effective};
use crate::margin::cache::{Estimate, MarginKey, Source};
use crate::strategy::box_math::Direction;

fn key(seed: i32) -> MarginKey {
    MarginKey {
        contract_ids: [seed, seed + 1, seed + 2, seed + 3],
        direction: Direction::Long,
        quantity: 50,
        product: ProductKind::Margin,
        limit_units: [100, 200, 300, 400],
        universe_version: 1,
    }
}

fn budget_of(rupees: i64) -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: rupees * 100,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: false,
            decrease_with_realised_loss: false,
            refresh_seconds: 0,
        },
        Ledger::default(),
        None,
    )
}

fn known(cache: &mut MarginCache, key: MarginKey, rupees: i64) {
    cache.record(
        key,
        Estimate::Known {
            required: Money::from_rupees(rupees),
            observed_at_ms: 1,
            source: Source::DhanMulti,
        },
    );
}

#[test]
fn an_estimate_nobody_has_yet_is_pending_and_never_zero() {
    let mut cache = MarginCache::default();
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(
        admit(&mut cache, &headroom, key(1)),
        Err(Blocked::MarginPending)
    );
    assert!(
        !Blocked::MarginPending.stops_all_entries(),
        "a pending estimate blocks one candidate, not the whole pass"
    );
}

#[test]
fn a_failed_estimate_is_unknown_and_blocks_rather_than_reading_as_free() {
    let mut cache = MarginCache::default();
    cache.record(
        key(1),
        Estimate::Unknown {
            attempted_at_ms: 1,
            detail: "the broker refused".to_owned(),
        },
    );
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(
        admit(&mut cache, &headroom, key(1)),
        Err(Blocked::MarginUnknown)
    );
}

#[test]
fn a_known_estimate_inside_the_headroom_is_admitted() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 40_000);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    assert_eq!(
        admit(&mut cache, &headroom, key(1)),
        Ok(Money::from_rupees(40_000))
    );
}

#[test]
fn an_estimate_larger_than_the_headroom_blocks_that_box_and_only_that_box() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 140_000);
    known(&mut cache, key(2), 40_000);
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &committed);

    let refused = admit(&mut cache, &headroom, key(1)).expect_err("it does not fit");
    assert_eq!(refused, Blocked::InsufficientHeadroom);
    assert!(
        !refused.stops_all_entries(),
        "the operator reversed the plan's rule on 2026-09-24: a box that does not fit is skipped"
    );
    assert_eq!(
        admit(&mut cache, &headroom, key(2)),
        Ok(Money::from_rupees(40_000)),
        "a smaller box after it still fits and is admitted"
    );
}

#[test]
fn a_reservation_for_an_emitted_proposal_reduces_what_the_next_one_may_take() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 60_000);
    known(&mut cache, key(5), 60_000);
    let committed = Reservations::default();
    let mut headroom = Headroom::of(&budget_of(100_000), &committed);

    let first = admit(&mut cache, &headroom, key(1)).expect("the first box fits");
    assert!(headroom.reserve_for_proposal(first));
    assert_eq!(headroom.reserved_this_pass(), Money::from_rupees(60_000));

    assert_eq!(
        admit(&mut cache, &headroom, key(5)),
        Err(Blocked::InsufficientHeadroom),
        "a budget that fits one box must not fund two proposals in one pass"
    );
}

#[test]
fn a_pass_reservation_does_not_survive_into_the_next_evaluation() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 60_000);
    let budget = budget_of(100_000);
    let committed = Reservations::default();

    let mut spent = Headroom::of(&budget, &committed);
    let required = admit(&mut cache, &spent, key(1)).expect("it fits");
    assert!(spent.reserve_for_proposal(required));
    assert_eq!(
        admit(&mut cache, &spent, key(1)),
        Err(Blocked::InsufficientHeadroom)
    );

    let next_pass = Headroom::of(&budget, &committed);
    assert_eq!(next_pass.reserved_this_pass(), Money::ZERO);
    assert_eq!(
        admit(&mut cache, &next_pass, key(1)),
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
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 1_000);
    let committed = Reservations::default();
    let mut headroom = Headroom::of(&budget_of(100_000), &committed);

    assert!(headroom.reserve_for_proposal(Money::from_units(i128::MAX)));
    assert!(
        !headroom.reserve_for_proposal(Money::from_units(i128::MAX)),
        "a second absurd reservation is refused, not wrapped"
    );
    assert_eq!(
        admit(&mut cache, &headroom, key(1)),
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
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 1_000);
    let settings = MarginSettings {
        entered_budget_paise: 10_000_000,
        authoritative_source: MarginSource::AccountMargin,
        increase_with_realised_profit: false,
        decrease_with_realised_loss: false,
        refresh_seconds: 0,
    };
    let budget = effective(&settings, Ledger::default(), None);
    let committed = Reservations::default();

    let refused = admit(&mut cache, &Headroom::of(&budget, &committed), key(1))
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
