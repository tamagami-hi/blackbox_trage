use std::collections::BTreeMap;
use std::sync::Arc;

use crate::box_arbitrage::execution::line::InFlight;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::strategy::box_math::Direction;
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::config::WatcherConfig;
use crate::box_arbitrage::watcher::evaluator::{Evaluation, Scratch, evaluate};
use crate::box_arbitrage::watcher::support::{
    box_ladder, config, nothing_live, planned, primed_admission, primed_admission_at, snapshot_with,
};
use crate::control::profiles::Duplication;
use crate::market_data::snapshot::EvaluationSnapshot;

type Strikes = (i64, i64);

fn multiple() -> WatcherConfig {
    WatcherConfig {
        duplication: Duplication::MultiplePerUnderlying,
        ..config(ScanBand::Three, true, -1_000_000)
    }
}

fn one_underlying() -> EvaluationSnapshot {
    snapshot_with(7, 500, &box_ladder)
}

fn pass(
    snapshot: &EvaluationSnapshot,
    settings: &WatcherConfig,
    live: &Exposure,
    in_flight: InFlight,
) -> Evaluation {
    let selector = planned(snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let mut admission = primed_admission(snapshot, plan, settings);
    admission.in_flight = in_flight;
    evaluate(
        snapshot,
        plan,
        settings,
        &mut Scratch::default(),
        &mut admission.state(),
        live,
    )
}

fn strikes_of(outcome: &Evaluation) -> Vec<Strikes> {
    let mut strikes: Vec<Strikes> = outcome
        .proposals
        .iter()
        .map(|proposal| (proposal.lower_strike_units, proposal.upper_strike_units))
        .collect();
    strikes.sort_unstable();
    strikes
}

fn nets_in(direction: Direction, snapshot: &EvaluationSnapshot) -> BTreeMap<Strikes, i128> {
    let settings = WatcherConfig {
        long_enabled: direction == Direction::Long,
        short_enabled: direction == Direction::Short,
        ..multiple()
    };
    pass(snapshot, &settings, &nothing_live(), InFlight::default())
        .proposals
        .iter()
        .map(|proposal| {
            (
                (proposal.lower_strike_units, proposal.upper_strike_units),
                proposal.economics.expected_net.units(),
            )
        })
        .collect()
}

fn live_on(box_key: String) -> Exposure {
    Exposure {
        live_keys: [Arc::from(box_key.as_str())].into_iter().collect(),
        ..Exposure::default()
    }
}

fn reversed_key(outcome: &Evaluation, at: usize) -> String {
    let proposal = &outcome.proposals[at];
    let (pair, direction) = proposal
        .box_id()
        .rsplit_once('|')
        .map(|(pair, direction)| (pair.to_owned(), direction.to_owned()))
        .expect("a box key ends with its direction");
    let other = if direction == Direction::Long.label() {
        Direction::Short.label()
    } else {
        Direction::Long.label()
    };
    format!("{pair}|{other}")
}

#[test]
fn every_pair_that_clears_the_gate_is_proposed_once_in_its_better_direction() {
    let snapshot = one_underlying();

    let outcome = pass(&snapshot, &multiple(), &nothing_live(), InFlight::default());
    let long = nets_in(Direction::Long, &snapshot);
    let short = nets_in(Direction::Short, &snapshot);

    let strikes = strikes_of(&outcome);
    let mut distinct = strikes.clone();
    distinct.dedup();
    assert!(
        strikes.len() > 1,
        "several boxes on one underlying are proposed, not only the best: {strikes:?}"
    );
    assert_eq!(strikes, distinct, "no pair is proposed twice in one pass");
    assert!(
        strikes
            .windows(2)
            .any(|pair| pair[0].1 == pair[1].0 || pair[0].0 == pair[1].0),
        "boxes that share a strike are independent, so both are proposed: {strikes:?}"
    );
    for proposal in &outcome.proposals {
        let at = (proposal.lower_strike_units, proposal.upper_strike_units);
        let best = long
            .get(&at)
            .copied()
            .max(short.get(&at).copied())
            .expect("the pair qualifies in some direction");
        assert_eq!(
            proposal.economics.expected_net.units(),
            best,
            "a pair qualifying long and short proposes the higher expected net, at {at:?}"
        );
    }
}

#[test]
fn a_pair_open_is_skipped_before_pricing_in_either_direction() {
    let snapshot = one_underlying();
    let settings = multiple();
    let free = pass(&snapshot, &settings, &nothing_live(), InFlight::default());
    let held = (
        free.proposals[0].lower_strike_units,
        free.proposals[0].upper_strike_units,
    );
    let reversed = reversed_key(&free, 0);

    let open = pass(
        &snapshot,
        &settings,
        &live_on(reversed.clone()),
        InFlight::default(),
    );

    assert!(
        !strikes_of(&open).contains(&held),
        "a pair open the other way is never proposed again: {held:?}"
    );
    assert_eq!(
        open.proposals.len(),
        free.proposals.len() - 1,
        "only that pair is held back while its box is open and locked; one still entering holds \
         the whole underlying (EVAL-13)"
    );
    assert_eq!(
        open.depth.evaluated + 2,
        free.depth.evaluated,
        "a pair open is skipped before it is priced, in both directions"
    );
    assert_eq!(open.duplication.pair_taken, 2);
}

#[test]
fn headroom_is_taken_in_expected_net_order() {
    let snapshot = one_underlying();
    let settings = multiple();
    let unlimited = pass(&snapshot, &settings, &nothing_live(), InFlight::default());
    let best = unlimited
        .proposals
        .iter()
        .map(|proposal| proposal.economics.expected_net)
        .max()
        .expect("something qualifies");

    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let mut admission = primed_admission_at(&snapshot, plan, &settings, 60_000, 100_000);
    let one_fits = evaluate(
        &snapshot,
        plan,
        &settings,
        &mut Scratch::default(),
        &mut admission.state(),
        &nothing_live(),
    );

    assert_eq!(one_fits.proposals.len(), 1, "sixty thousand fits once");
    assert_eq!(
        one_fits.proposals[0].economics.expected_net, best,
        "a shortfall drops the smallest nets, never the best"
    );
    assert!(one_fits.admission.insufficient_headroom > 0);
}

#[test]
fn with_one_per_underlying_nothing_changes() {
    let snapshot = one_underlying();
    let settings = config(ScanBand::Three, true, -1_000_000);

    let free = pass(&snapshot, &settings, &nothing_live(), InFlight::default());
    assert_eq!(free.proposals.len(), 1, "one best box per underlying");

    let other_pair = {
        let everything = pass(&snapshot, &multiple(), &nothing_live(), InFlight::default());
        let chosen = (
            free.proposals[0].lower_strike_units,
            free.proposals[0].upper_strike_units,
        );
        let at = everything
            .proposals
            .iter()
            .position(|proposal| {
                (proposal.lower_strike_units, proposal.upper_strike_units) != chosen
            })
            .expect("another pair qualifies");
        everything.proposals[at].box_id()
    };
    let held = pass(
        &snapshot,
        &settings,
        &live_on(other_pair),
        InFlight::default(),
    );
    assert!(
        held.proposals.is_empty(),
        "a box open on the underlying holds back every other, as today"
    );
    assert_eq!(held.duplication.underlying_held, 1);
    assert_eq!(held.duplication.pair_taken, 0);
}

#[test]
fn an_underlying_with_a_box_mid_way_is_skipped_whole_before_anything_is_priced() {
    let snapshot = one_underlying();
    let settings = multiple();
    let free = pass(&snapshot, &settings, &nothing_live(), InFlight::default());
    assert!(!free.proposals.is_empty());
    let symbol = Arc::clone(&free.proposals[0].symbol);
    let elsewhere = format!("{symbol}|2026-10-29|1|2|long");

    let unsettled = pass(
        &snapshot,
        &settings,
        &Exposure {
            unsettled: [Arc::clone(&symbol)].into_iter().collect(),
            ..Exposure::default()
        },
        InFlight::default(),
    );
    let entering = pass(
        &snapshot,
        &settings,
        &nothing_live(),
        InFlight {
            entries: [Arc::from(elsewhere.as_str())].into_iter().collect(),
            ..InFlight::default()
        },
    );

    for (what, outcome) in [("mid-way", &unsettled), ("entering", &entering)] {
        assert!(
            outcome.proposals.is_empty(),
            "with a box {what} on {symbol}, nothing on it is proposed (EVAL-13)"
        );
        assert_eq!(outcome.duplication.underlying_held, 1);
        assert_eq!(
            outcome.depth.evaluated, 0,
            "no quote or margin call is spent on an entry the executioner would refuse"
        );
    }
}
