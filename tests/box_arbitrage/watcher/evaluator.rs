use super::*;

use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, BoxRequest, Direction, LegQuote, evaluate_entry,
};
use crate::box_arbitrage::strategy::oracle::evaluate_entry_slowly;
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::support::{
    LOT, STEP, box_ladder, config, nothing_live, planned, primed_admission, primed_admission_at,
    snapshot_with,
};

fn legs_for(
    snapshot: &crate::market_data::snapshot::EvaluationSnapshot,
    lower: &StrikeSummary,
    upper: &StrikeSummary,
) -> [LegQuote; BOX_LEGS] {
    let quote = |at: usize| {
        let contract = snapshot.contract(at).expect("the contract is projected");
        LegQuote {
            depth: contract.depth,
            terms: contract.terms,
        }
    };
    [
        quote(lower.call),
        quote(upper.call),
        quote(upper.put),
        quote(lower.put),
    ]
}

#[test]
fn the_factorisation_equals_the_slow_oracle_on_every_pair_and_direction() {
    let snapshot = snapshot_with(7, 40, &box_ladder);
    let settings = config(ScanBand::Three, true, -1_000_000);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan is built");
    let window = &plan.windows[0];
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");

    let summaries: Vec<StrikeSummary> = window
        .strikes
        .iter()
        .map(|slot| {
            summarise(
                &snapshot,
                *slot,
                Arm::DepthAware,
                quantity,
                &settings.card,
                0,
            )
        })
        .collect();
    assert!(summaries.len() >= 5);

    let mut compared = 0;
    for (at, lower) in summaries.iter().enumerate() {
        for upper in summaries.iter().skip(at + 1) {
            for direction in [Direction::Long, Direction::Short] {
                let folded = price_pair(lower, upper, direction, quantity, &settings.budgets)
                    .expect("the folded pair prices");

                let legs = legs_for(&snapshot, lower, upper);
                let request = BoxRequest {
                    legs: &legs,
                    lower_strike_units: lower.strike_units,
                    upper_strike_units: upper.strike_units,
                    direction,
                    lot_multiplier: 1,
                };
                let direct = evaluate_entry(&request, &settings.card, &settings.budgets)
                    .expect("the four-leg path prices");
                let slow = evaluate_entry_slowly(&request, &settings.card, &settings.budgets)
                    .expect("the oracle prices");

                assert_eq!(folded.debit, direct.debit, "debit, {direction:?}");
                assert_eq!(folded.debit, slow.debit, "debit against oracle");
                assert_eq!(folded.gross_edge, direct.gross_edge);
                assert_eq!(folded.gross_edge, slow.gross_edge);
                assert_eq!(
                    folded.entry_charges, direct.entry_charges,
                    "folded fees must equal per-leg fees"
                );
                assert_eq!(folded.entry_charges, slow.entry_charges);
                assert_eq!(folded.exit_charge_estimate, direct.exit_charge_estimate);
                assert_eq!(folded.exit_charge_estimate, slow.exit_charge_estimate);
                assert_eq!(folded.expected_net, direct.expected_net);
                assert_eq!(folded.expected_net, slow.expected_net);
                compared += 1;
            }
        }
    }
    assert_eq!(
        compared, 42,
        "seven strikes give 21 pairs in both directions"
    );
}

#[test]
fn a_strike_with_thin_call_bids_still_prices_every_box_that_only_buys_that_call() {
    let mut snapshot = snapshot_with(7, 40, &box_ladder);
    let settings = config(ScanBand::Three, true, -1_000_000);
    let selector = planned(&snapshot, ScanBand::Three);
    let window = selector.plan().expect("a plan is built").windows[0].clone();
    let thin = window.strikes[2];
    for level in &mut snapshot.contracts[thin.call].depth {
        level.bid.quantity = 1;
    }
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let summaries: Vec<StrikeSummary> = window
        .strikes
        .iter()
        .map(|slot| {
            summarise(
                &snapshot,
                *slot,
                Arm::DepthAware,
                quantity,
                &settings.card,
                0,
            )
        })
        .collect();

    let (mut priced, mut refused) = (0, 0);
    for (at, lower) in summaries.iter().enumerate() {
        for upper in summaries.iter().skip(at + 1) {
            for direction in [Direction::Long, Direction::Short] {
                let folded = price_pair(lower, upper, direction, quantity, &settings.budgets);
                let legs = legs_for(&snapshot, lower, upper);
                let request = BoxRequest {
                    legs: &legs,
                    lower_strike_units: lower.strike_units,
                    upper_strike_units: upper.strike_units,
                    direction,
                    lot_multiplier: 1,
                };
                let slow = evaluate_entry_slowly(&request, &settings.card, &settings.budgets);
                assert_eq!(
                    folded.is_some(),
                    slow.is_ok(),
                    "{} to {} {direction:?}: the fold and the oracle disagree on whether it prices",
                    lower.strike_units,
                    upper.strike_units
                );
                if let (Some(folded), Ok(slow)) = (folded, slow) {
                    assert_eq!(folded.expected_net, slow.expected_net);
                    assert_eq!(folded.entry_charges, slow.entry_charges);
                    priced += 1;
                } else {
                    refused += 1;
                }
            }
        }
    }
    assert_eq!(
        refused, 6,
        "only boxes that sell the thin call are unpriceable: long with it upper, short with it lower"
    );
    assert_eq!(priced, 36);
}

#[test]
fn the_touch_arm_prices_a_book_too_thin_for_the_depth_arm() {
    let snapshot = snapshot_with(5, 0, &box_ladder);
    let settings = config(ScanBand::Two, true, -1_000_000);
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    let slot = snapshot.underlyings[0].strikes[0];

    let touch = summarise(&snapshot, slot, Arm::TouchOnly, quantity, &settings.card, 0);
    let depth = summarise(
        &snapshot,
        slot,
        Arm::DepthAware,
        quantity,
        &settings.card,
        0,
    );

    assert!(
        touch.bundle.is_some(),
        "the touch arm assumes the quantity at level one"
    );
    assert!(
        depth.bundle.is_none(),
        "one unit per level cannot fill fifty, so the depth arm refuses"
    );
}

#[test]
fn both_arms_are_counted_on_every_pass_and_only_one_authorises() {
    let snapshot = snapshot_with(5, 0, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let touch_authorises = config(ScanBand::Two, false, -1_000_000);
    let mut admission = primed_admission(&snapshot, plan, &touch_authorises);
    let outcome = evaluate(
        &snapshot,
        plan,
        &touch_authorises,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(
        outcome.touch.evaluated > 0,
        "the touch arm prices this thin book"
    );
    assert!(
        outcome.depth.unpriced > 0,
        "the depth arm cannot fill, and that is counted rather than hidden"
    );
    assert_eq!(outcome.depth.evaluated, 0);
    assert!(
        !outcome.proposals.is_empty(),
        "with quantity awareness off the touch arm may authorise"
    );

    let depth_authorises = config(ScanBand::Two, true, -1_000_000);
    let mut admission = primed_admission(&snapshot, plan, &depth_authorises);
    let guarded = evaluate(
        &snapshot,
        plan,
        &depth_authorises,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );
    assert!(
        guarded.touch.evaluated > 0,
        "the touch arm is still measured when it cannot authorise"
    );
    assert!(
        guarded.proposals.is_empty(),
        "the depth arm cannot fill, so nothing reaches admission"
    );
}

#[test]
fn the_measured_arms_are_identical_when_the_book_is_deep_enough_at_level_one() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let settings = config(ScanBand::Two, true, -1_000_000);

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(outcome.touch.evaluated, outcome.depth.evaluated);
    assert_eq!(
        outcome.touch.best_net_units, outcome.depth.best_net_units,
        "a book that fills at level one makes the two arms agree exactly"
    );
}

#[test]
fn a_gate_that_nothing_clears_yields_no_proposal_but_still_counts_every_pair() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let settings = config(ScanBand::Two, true, 1_000_000);

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(outcome.depth.evaluated > 0);
    assert_eq!(outcome.depth.qualified, 0);
    assert!(outcome.proposals.is_empty());
    assert!(
        outcome.depth.best_net_units.is_some(),
        "the best net is recorded even when it fails the gate"
    );
}

#[test]
fn no_direction_enabled_evaluates_nothing() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.long_enabled = false;
    settings.short_enabled = false;

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(outcome.touch.evaluated, 0);
    assert_eq!(outcome.depth.evaluated, 0);
    assert!(outcome.proposals.is_empty());
}

#[test]
fn a_proposal_names_its_four_contracts_in_role_order_and_carries_a_box_id() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let settings = config(ScanBand::Two, true, -1_000_000);

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );
    let candidate = outcome.proposals.first().expect("a proposal");

    assert_eq!(candidate.contract_ids.len(), BOX_LEGS);
    assert!(candidate.box_id().contains("SYN0"));
    assert!(candidate.box_id().contains("2026-09-29"));
    assert!(candidate.box_id().ends_with(candidate.direction.label()));
    assert_eq!(candidate.quantity.units(), LOT);
    assert_eq!(
        candidate.legs[0].side,
        crate::box_arbitrage::strategy::box_math::Role::LowerCall.entry_side(candidate.direction),
        "the first leg is the lower call on the side its direction requires"
    );
}

#[test]
fn a_box_dhans_quote_refuted_gives_way_to_the_next_best_until_its_disputed_book_moves() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Three, true, -1_000_000);
    let pass = |live: &crate::box_arbitrage::execution::orders::Exposure| {
        let mut admission = primed_admission(&snapshot, plan, &settings);
        evaluate(
            &snapshot,
            plan,
            &settings,
            &mut Scratch::default(),
            &mut admission.state(),
            live,
            1_000,
        )
    };
    let first = pass(&nothing_live());
    let best = first.proposals.first().expect("a proposal").clone();
    let revisions = best.legs_at.map(|at| {
        snapshot
            .contract(at)
            .map_or(0, |contract| contract.book_revision)
    });
    let refuted_on =
        |stale: [Option<u64>; BOX_LEGS]| crate::box_arbitrage::execution::orders::Exposure {
            refuted: vec![crate::box_arbitrage::execution::orders::Refutation {
                security_ids: best.contract_ids,
                direction: best.direction,
                generation: snapshot.generation,
                stale,
                until_ms: None,
            }],
            ..nothing_live()
        };

    let held_back = pass(&refuted_on([
        None,
        Some(revisions[1]),
        Some(revisions[2]),
        None,
    ]));
    assert_eq!(held_back.duplication.refuted, 1);
    assert!(
        held_back
            .proposals
            .iter()
            .all(|proposal| proposal.box_id() != best.box_id()),
        "the refuted box is not proposed again on the same book"
    );
    assert_eq!(
        held_back.proposals.len(),
        1,
        "the next best box is proposed instead"
    );

    let moved = pass(&refuted_on([None, Some(revisions[1] + 1), None, None]));
    assert_eq!(moved.duplication.refuted, 0);
    assert_eq!(
        moved.proposals.first().map(Candidate::box_id),
        Some(best.box_id()),
        "a new book on a disputed leg earns the box a fresh look"
    );
}

#[test]
fn one_proposal_per_underlying_is_the_best_expected_net() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let settings = config(ScanBand::Three, true, -1_000_000);

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(outcome.proposals.len(), 1, "one underlying, one proposal");
    let best = outcome.proposals[0].economics.expected_net;
    assert_eq!(
        Some(best.units()),
        outcome.depth.best_net_units,
        "the emitted proposal is the best net the arm measured"
    );
}

#[test]
fn an_unpriced_margin_blocks_a_candidate_without_stopping_the_pass() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();
    let mut admission = crate::box_arbitrage::watcher::support::empty_admission();

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(
        outcome.depth.evaluated + outcome.depth.unpriced,
        0,
        "margin filters before the watcher prices, so an unmeasured width is never priced"
    );
    assert!(
        outcome.proposals.is_empty(),
        "an estimate nobody has fetched must not authorise an entry"
    );
    assert_eq!(outcome.admission.admitted, 0);
    assert_eq!(
        outcome.admission.margin_pending, 20,
        "ten pairs in two directions, each filtered and counted once"
    );
    assert!(
        !outcome.admission.entries_stopped,
        "a pending estimate is not a reason to stop the whole pass"
    );
}

#[test]
fn a_budget_that_fits_one_box_funds_one_underlying_and_skips_what_no_longer_fits() {
    let snapshot = crate::box_arbitrage::watcher::support::snapshot_of(3, 5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();
    let mut admission = crate::box_arbitrage::watcher::support::primed_admission_at(
        &snapshot, plan, &settings, 60_000, 100_000,
    );

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(
        plan.windows.len(),
        3,
        "three underlyings compete for one budget"
    );
    assert_eq!(
        outcome.admission.admitted, 1,
        "one box of sixty thousand fits a hundred thousand once"
    );
    assert_eq!(outcome.proposals.len(), 1);
    assert!(outcome.admission.insufficient_headroom > 0);
    assert!(
        !outcome.admission.entries_stopped,
        "a box that does not fit is skipped; it is not a reason to stop every other entry"
    );
    assert_eq!(
        outcome.reserved_this_pass,
        Money::from_rupees(60_000),
        "only the emitted proposal reserves, not every candidate that was priced"
    );
}

#[test]
fn a_box_too_big_for_the_budget_does_not_stop_smaller_ones_elsewhere() {
    let snapshot = crate::box_arbitrage::watcher::support::snapshot_of(3, 5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let first = Arc::clone(&snapshot.underlyings[plan.windows[0].underlying].symbol);
    let mut scratch = Scratch::default();
    let mut admission = crate::box_arbitrage::watcher::support::primed_admission_with(
        &snapshot,
        plan,
        &settings,
        |key| {
            if key.symbol == first { 120_000 } else { 40_000 }
        },
        100_000,
    );

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(
        outcome.admission.insufficient_headroom > 0,
        "the first underlying's boxes cost more than the whole budget"
    );
    assert_eq!(
        outcome.admission.admitted, 2,
        "the other two underlyings each fit, and together they fit too"
    );
    assert_eq!(outcome.reserved_this_pass, Money::from_rupees(80_000));
    assert!(!outcome.admission.entries_stopped);
}

#[test]
fn margin_already_in_flight_is_not_spent_a_second_time() {
    let snapshot = crate::box_arbitrage::watcher::support::snapshot_of(3, 5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();
    let mut admission = crate::box_arbitrage::watcher::support::primed_admission_at(
        &snapshot, plan, &settings, 60_000, 100_000,
    );
    admission.in_flight = crate::box_arbitrage::execution::line::InFlight {
        margin: Some(Money::from_rupees(60_000)),
        ..crate::box_arbitrage::execution::line::InFlight::default()
    };

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(
        outcome.depth.evaluated + outcome.depth.unpriced,
        0,
        "no width fits the forty thousand left, so nothing reaches the watcher"
    );
    assert!(
        outcome.proposals.is_empty(),
        "sixty thousand already sent leaves forty, and no box here costs less than sixty"
    );
    assert_eq!(outcome.admission.admitted, 0);
    assert!(outcome.admission.insufficient_headroom > 0);
}

#[test]
fn only_the_emitted_proposal_reserves_not_every_candidate_that_passed_admission() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();
    let mut admission = crate::box_arbitrage::watcher::support::primed_admission_at(
        &snapshot, plan, &settings, 1_000, 10_000_000,
    );

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(
        outcome.depth.qualified > 1,
        "many candidates qualify on this book"
    );
    assert_eq!(
        outcome.proposals.len(),
        1,
        "one underlying emits one proposal"
    );
    assert_eq!(
        outcome.reserved_this_pass,
        Money::from_rupees(1_000),
        "twenty qualifying candidates must not reserve twenty boxes of margin"
    );
    assert_eq!(outcome.admission.admitted, 1);
}

#[test]
fn the_evaluator_reaches_no_broker_and_no_clock_of_its_own() {
    for source in [
        include_str!("../../../src/box_arbitrage/watcher/evaluator.rs"),
        include_str!("../../../src/box_arbitrage/watcher/pairs.rs"),
    ] {
        pure(source);
    }
}

fn pure(source: &str) {
    for forbidden in [
        "await",
        "reqwest",
        "Client",
        "tokio",
        "std::fs",
        "Instant",
        "SystemTime",
        "println",
    ] {
        assert!(
            !source.contains(forbidden),
            "the evaluator must not mention {forbidden}"
        );
    }
}

#[test]
fn a_box_the_touch_arm_qualifies_and_the_depth_arm_cannot_fill_is_named_as_missed() {
    let snapshot = snapshot_with(5, 0, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let depth_authorises = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();
    let mut admission = primed_admission(&snapshot, plan, &depth_authorises);

    let outcome = evaluate(
        &snapshot,
        plan,
        &depth_authorises,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(
        outcome.touch.qualified > 0,
        "the touch arm qualifies on this book"
    );
    assert_eq!(
        outcome.depth.qualified, 0,
        "one unit a level cannot fill a lot"
    );
    assert_eq!(
        outcome.missed.len(),
        outcome.touch.qualified.min(MAX_MISSED_PER_PASS),
        "every box touch took and depth refused is named, up to the cap"
    );
    let first = &outcome.missed[0];
    assert!(first.box_id.contains('|'), "{}", first.box_id);
    assert_eq!(
        first.depth_net, None,
        "the depth arm could not price it at all"
    );
    assert!(first.touch_net >= depth_authorises.budgets.entry_gate);
}

#[test]
fn a_book_deep_enough_for_both_arms_misses_nothing() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();
    let mut admission = primed_admission(&snapshot, plan, &settings);

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(outcome.depth.qualified > 0);
    assert!(outcome.missed.is_empty());
}

#[test]
fn a_detection_counts_every_qualifying_box_of_its_underlying_and_names_the_best() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let settings = config(ScanBand::Three, true, -1_000_000);
    let mut admission = primed_admission(&snapshot, plan, &settings);

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(
        outcome.detected.len(),
        1,
        "one underlying detected once per pass"
    );
    let found = &outcome.detected[0];
    assert_eq!(
        found.qualified, outcome.depth.qualified,
        "the count is the authorising arm's, not the sum of both arms"
    );
    assert_eq!(Some(found.best_net.units()), outcome.depth.best_net_units);

    let unreachable = config(ScanBand::Three, true, 1_000_000_000);
    let mut admission = primed_admission(&snapshot, plan, &unreachable);
    let quiet = evaluate(
        &snapshot,
        plan,
        &unreachable,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );
    assert!(
        quiet.detected.is_empty(),
        "nothing cleared the gate, so nothing is detected"
    );
}

#[test]
fn a_per_unit_gate_scaled_by_the_quantity_overrides_a_flat_gate_every_box_clears() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let mut settings = config(ScanBand::Three, true, -1_000_000);
    settings.per_unit.entry_gate = Money::from_rupees(1_000_000);

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert!(outcome.proposals.is_empty());
    assert_eq!(outcome.depth.qualified, 0);
    assert!(outcome.depth.evaluated > 0);
}

#[test]
fn margin_filters_boxes_at_their_real_width_before_the_watcher_prices_them() {
    let mut snapshot = snapshot_with(7, 500, &box_ladder);
    let gap = snapshot.underlyings[0].strikes[4];
    snapshot.contracts[gap.call].book_live = false;
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    assert_eq!(plan.windows[0].strikes.len(), 6);
    let mut scratch = Scratch::default();
    let settings = config(ScanBand::Three, true, -1_000_000);
    let mut admission = crate::box_arbitrage::watcher::support::primed_admission_with(
        &snapshot,
        plan,
        &settings,
        |key| {
            if key.upper_strike_units - key.lower_strike_units == STEP {
                1
            } else {
                1_000_000_000
            }
        },
        100_000_000,
    );

    let outcome = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );

    assert_eq!(
        outcome.depth.evaluated + outcome.depth.unpriced,
        8,
        "four pairs one strike step apart, in two directions; the pair either side of the \
         missing strike is two steps wide and its margin does not fit"
    );
    assert_eq!(outcome.admission.insufficient_headroom, 22);
    assert!(
        outcome
            .proposals
            .iter()
            .all(|proposal| { proposal.upper_strike_units - proposal.lower_strike_units == STEP })
    );
}

#[test]
fn a_detected_row_carries_the_branch_the_pass_took() {
    let snapshot = snapshot_with(5, 40, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let proposed = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );
    let detected = &proposed.detected[0];
    assert_eq!(detected.status, Qualifying::Proposed);
    assert_eq!(
        proposed.proposals[0].box_id(),
        crate::box_arbitrage::watcher::evaluator::box_key(
            &detected.symbol,
            &detected.expiry,
            detected.lower_strike_units,
            detected.upper_strike_units,
            detected.direction,
        ),
        "the row names the box the pass proposed"
    );
    assert_eq!(
        detected.margin_required,
        proposed.proposals[0].margin_required
    );
    assert_eq!(
        detected.gross_edge,
        proposed.proposals[0].economics.gross_edge
    );
    assert!(detected.qualified > 1, "many boxes qualify on this book");

    let held = crate::box_arbitrage::execution::orders::Exposure {
        live_keys: std::iter::once(std::sync::Arc::from(
            proposed.proposals[0].box_id().as_str(),
        ))
        .collect(),
        ..crate::box_arbitrage::execution::orders::Exposure::default()
    };
    let mut admission = primed_admission(&snapshot, plan, &settings);
    let again = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &held,
        1_000,
    );
    assert_eq!(again.detected[0].status, Qualifying::AlreadyLive);
    assert!(again.proposals.is_empty());

    let mut refuted: Vec<crate::box_arbitrage::execution::orders::Refutation> = Vec::new();
    let mut rounds = 0;
    let status = loop {
        let live = crate::box_arbitrage::execution::orders::Exposure {
            refuted: refuted.clone(),
            ..crate::box_arbitrage::execution::orders::Exposure::default()
        };
        let mut admission = primed_admission(&snapshot, plan, &settings);
        let outcome = evaluate(
            &snapshot,
            plan,
            &settings,
            &mut scratch,
            &mut admission.state(),
            &live,
            1_000,
        );
        match outcome.proposals.first() {
            Some(proposal) => refuted.push(crate::box_arbitrage::execution::orders::Refutation {
                security_ids: proposal.contract_ids,
                direction: proposal.direction,
                generation: snapshot.generation,
                stale: [None; BOX_LEGS],
                until_ms: None,
            }),
            None => break outcome.detected[0].status,
        }
        rounds += 1;
        assert!(
            rounds < 200,
            "the pass keeps proposing after every refutation"
        );
    };
    assert_eq!(
        status,
        Qualifying::Refuted,
        "with every box Dhan disputed, the row says so rather than disappearing"
    );

    let crowded = crate::box_arbitrage::watcher::support::snapshot_of(3, 5, 500, &box_ladder);
    let selector = planned(&crowded, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut poor = primed_admission_at(&crowded, plan, &settings, 60_000, 100_000);
    let short = evaluate(
        &crowded,
        plan,
        &settings,
        &mut scratch,
        &mut poor.state(),
        &nothing_live(),
        1_000,
    );
    assert_eq!(plan.windows.len(), 3);
    assert_eq!(short.proposals.len(), 1);
    assert!(short.admission.insufficient_headroom > 0);
    assert_eq!(
        short.detected.len(),
        1,
        "Margin Sense filters a box short of headroom before it is priced, so it never qualifies \
         and never reaches the table; the empty reason is where that block is named"
    );
}

#[test]
fn a_box_held_by_dhans_pause_stays_held_however_its_legs_move() {
    let snapshot = snapshot_with(5, 40, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let settings = config(ScanBand::Two, true, -1_000_000);
    let mut scratch = Scratch::default();

    let mut admission = primed_admission(&snapshot, plan, &settings);
    let open = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
        1_000,
    );
    let best = open.proposals.first().expect("a proposal").clone();

    let paused = crate::box_arbitrage::execution::orders::Exposure {
        refuted: vec![crate::box_arbitrage::execution::orders::Refutation {
            security_ids: best.contract_ids,
            direction: best.direction,
            generation: snapshot.generation.wrapping_add(7),
            stale: [None; BOX_LEGS],
            until_ms: Some(5_000),
        }],
        ..nothing_live()
    };

    let mut at = |now_ms: i64| {
        let mut admission = primed_admission(&snapshot, plan, &settings);
        let mut state = admission.state();
        state.now_ms = now_ms;
        let outcome = evaluate(
            &snapshot,
            plan,
            &settings,
            &mut scratch,
            &mut state,
            &paused,
            1_000,
        );
        (
            outcome
                .proposals
                .iter()
                .any(|proposal| proposal.contract_ids == best.contract_ids),
            outcome.duplication.refuted,
        )
    };

    assert_eq!(
        at(4_999),
        (false, 1),
        "inside the pause the box is held even though no leg's revision matches and the feed \
         generation has moved on"
    );
    assert_eq!(
        at(5_000),
        (true, 0),
        "at the moment the pause ends the box is proposed again, with no tick needed"
    );
}
