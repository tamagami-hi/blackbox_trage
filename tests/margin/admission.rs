use super::*;

use crate::control::profiles::{MarginSettings, MarginSource};
use crate::margin::budget::{Ledger, effective};
use crate::margin::cache::{Estimate, MarginKey, Product, Source};
use crate::strategy::box_math::Direction;

fn key(seed: i32) -> MarginKey {
    MarginKey {
        contract_ids: [seed, seed + 1, seed + 2, seed + 3],
        direction: Direction::Long,
        quantity: 50,
        product: Product::Margin,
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
    let reservations = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &reservations);

    assert_eq!(
        admit(&mut cache, headroom, key(1)),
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
    let reservations = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &reservations);

    assert_eq!(
        admit(&mut cache, headroom, key(1)),
        Err(Blocked::MarginUnknown)
    );
}

#[test]
fn a_known_estimate_inside_the_headroom_is_admitted() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 40_000);
    let reservations = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &reservations);

    assert_eq!(
        admit(&mut cache, headroom, key(1)),
        Ok(Money::from_rupees(40_000))
    );
}

#[test]
fn an_estimate_larger_than_the_headroom_stops_every_entry_not_just_this_one() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 140_000);
    let reservations = Reservations::default();
    let headroom = Headroom::of(&budget_of(100_000), &reservations);

    let refused = admit(&mut cache, headroom, key(1)).expect_err("it does not fit");
    assert_eq!(refused, Blocked::InsufficientHeadroom);
    assert!(
        refused.stops_all_entries(),
        "margin blocks admission rather than ranking it, so no later candidate is tried"
    );
}

#[test]
fn a_commitment_reduces_the_headroom_the_next_candidate_sees() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 60_000);
    known(&mut cache, key(5), 60_000);
    let budget = budget_of(100_000);
    let mut reservations = Reservations::default();

    let first = admit(&mut cache, Headroom::of(&budget, &reservations), key(1))
        .expect("the first box fits");
    assert!(reservations.commit(Arc::from("box-one"), first));

    assert_eq!(
        admit(&mut cache, Headroom::of(&budget, &reservations), key(5)),
        Err(Blocked::InsufficientHeadroom),
        "a budget that fits one box must not admit two"
    );
    assert_eq!(reservations.committed_total(), Money::from_rupees(60_000));
    assert_eq!(reservations.len(), 1);
}

#[test]
fn the_same_box_cannot_commit_twice() {
    let mut reservations = Reservations::default();
    let box_id: Arc<str> = Arc::from("box-one");

    assert!(reservations.commit(Arc::clone(&box_id), Money::from_rupees(10_000)));
    assert!(
        !reservations.commit(box_id, Money::from_rupees(10_000)),
        "a repeated tick must not reserve the same box twice"
    );
    assert_eq!(reservations.committed_total(), Money::from_rupees(10_000));
}

#[test]
fn nothing_in_this_phase_can_release_a_commitment() {
    let mut reservations = Reservations::default();
    reservations.commit(Arc::from("box-one"), Money::from_rupees(10_000));

    assert_eq!(reservations.len(), 1);
    assert_eq!(reservations.committed_total(), Money::from_rupees(10_000));
}

#[test]
fn an_unknown_account_figure_leaves_no_authoritative_budget_and_stops_entries() {
    let mut cache = MarginCache::default();
    known(&mut cache, key(1), 1_000);
    let mut settings = MarginSettings {
        entered_budget_paise: 10_000_000,
        authoritative_source: MarginSource::AccountMargin,
        increase_with_realised_profit: false,
        decrease_with_realised_loss: false,
    };
    settings.authoritative_source = MarginSource::AccountMargin;
    let budget = effective(&settings, Ledger::default(), None);
    let reservations = Reservations::default();

    let refused = admit(&mut cache, Headroom::of(&budget, &reservations), key(1))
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
