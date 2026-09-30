use super::*;

use crate::dhan::feed_packets::{Depth, DepthLevel, DepthSide};
use crate::dhan::instruments::master::OptionType;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::contract::ContractTerms;
use crate::market_data::snapshot::{CaptureStats, ContractQuote, EvaluationSnapshot};
use crate::market_data::spots::SpotKey;

const STEP: i64 = 100 * 100_000;
const NIFTY: SpotKey = SpotKey {
    segment: ExchangeSegment::IdxI,
    security_id: 13,
};

fn rest_spot(units: Option<i64>) -> Spots {
    Spots::from_prices(
        units.map(|units| (NIFTY, units)),
        tokio::time::Instant::now(),
        0,
    )
}

fn terms() -> ContractTerms {
    ContractTerms {
        lot_size: 75,
        tick_size_units: 5_000,
        freeze_quantity: 90_000,
    }
}

fn two_sided() -> Depth {
    let mut depth = Depth::default();
    depth[0] = DepthLevel {
        bid: DepthSide {
            price_units: Some(100 * 100_000),
            quantity: 5_000,
            orders: 1,
        },
        ask: DepthSide {
            price_units: Some(101 * 100_000),
            quantity: 5_000,
            orders: 1,
        },
    };
    depth
}

fn one_sided() -> Depth {
    let mut depth = two_sided();
    depth[0].ask = DepthSide::default();
    depth
}

fn quote(strike_units: i64, option_type: OptionType, depth: Depth, live: bool) -> ContractQuote {
    ContractQuote {
        segment: ExchangeSegment::NseFno,
        security_id: 1,
        option_type,
        strike_units,
        terms: terms(),
        depth,
        book_revision: 1,
        book_live: live,
        observed_us: Some(1),
    }
}

fn build_snapshot(strikes: usize, holed: Option<usize>) -> EvaluationSnapshot {
    let mut contracts = Vec::new();
    let mut slots = Vec::new();
    for at in 0..strikes {
        let strike_units = (at as i64 + 1) * STEP;
        let call = contracts.len();
        let depth = if holed == Some(at) {
            one_sided()
        } else {
            two_sided()
        };
        contracts.push(quote(strike_units, OptionType::Call, depth, true));
        contracts.push(quote(strike_units, OptionType::Put, depth, true));
        slots.push(StrikeSlot {
            strike_units,
            call,
            put: call + 1,
        });
    }

    EvaluationSnapshot {
        sequence: 1,
        generation: 1,
        universe_version: 1,
        captured_us: 10,
        newest_update_us: Some(5),
        underlyings: vec![UnderlyingQuote {
            symbol: std::sync::Arc::from("NIFTY"),
            expiry: std::sync::Arc::from("2026-09-29"),
            lot_size: 50,
            strike_step_units: STEP,
            spot: NIFTY,
            stock_option: false,
            strikes: slots,
        }],
        contracts,
        deep: Vec::new(),
        stats: CaptureStats::default(),
    }
}

#[test]
fn an_unconfigured_band_builds_no_plan_and_says_so() {
    let mut selector = Selector::new(None);
    let snapshot = build_snapshot(7, None);

    assert!(!selector.reconcile(&snapshot, &rest_spot(Some(4 * STEP))));
    assert!(selector.plan().is_none());
    assert_eq!(selector.band_label(), "unconfigured");
    assert_eq!(selector.summary().rebuilds, 0);
}

#[test]
fn the_atm_is_the_nearest_eligible_strike_and_a_tie_resolves_lower() {
    let strikes = [STEP, 2 * STEP, 3 * STEP];
    let slots: Vec<StrikeSlot> = strikes
        .iter()
        .enumerate()
        .map(|(at, units)| StrikeSlot {
            strike_units: *units,
            call: at * 2,
            put: at * 2 + 1,
        })
        .collect();

    assert_eq!(atm_index(&slots, 2 * STEP + 10), Some(1));
    assert_eq!(atm_index(&slots, 3 * STEP - 10), Some(2));
    assert_eq!(
        atm_index(&slots, 2 * STEP + STEP / 2),
        Some(1),
        "an exact tie takes the lower strike"
    );
    assert_eq!(atm_index(&[], 0), None);
}

#[test]
fn a_band_of_two_takes_five_strikes_and_ten_pairs() {
    let mut selector = Selector::new(Some(ScanBand::Two));
    let snapshot = build_snapshot(7, None);
    assert!(selector.reconcile(&snapshot, &rest_spot(Some(4 * STEP))));

    let plan = selector.plan().expect("a plan is built");
    let window = &plan.windows[0];
    assert_eq!(window.strikes.len(), 5);
    assert_eq!(window.pairs.len(), 10);
    assert!(window.complete);
    assert_eq!(plan.stats.eligible_underlyings, 1);
    assert_eq!(plan.stats.pairs, 10);
}

#[test]
fn a_band_of_three_at_a_chain_edge_uses_fewer_strikes_and_is_marked_incomplete() {
    let mut selector = Selector::new(Some(ScanBand::Three));
    let snapshot = build_snapshot(5, None);
    assert!(selector.reconcile(&snapshot, &rest_spot(Some(STEP))));

    let plan = selector.plan().expect("a plan is built");
    let window = &plan.windows[0];
    assert!(
        window.strikes.len() < 7,
        "the ladder cannot supply seven strikes at its edge"
    );
    assert!(!window.complete);
    assert_eq!(plan.stats.incomplete_windows, 1);
}

#[test]
fn a_strike_missing_one_side_of_its_book_is_excluded_and_counted() {
    let mut selector = Selector::new(Some(ScanBand::Two));
    let snapshot = build_snapshot(7, Some(3));
    assert!(selector.reconcile(&snapshot, &rest_spot(Some(4 * STEP))));

    let plan = selector.plan().expect("a plan is built");
    assert_eq!(plan.windows[0].strikes.len(), 4);
    assert_eq!(
        plan.stats.excluded_strikes, 1,
        "one strike is dropped, not one contract per side"
    );
    assert_eq!(plan.stats.eligible_strikes, 4);
    assert_eq!(plan.stats.pairs, 6);
}

#[test]
fn an_unpriced_underlying_yields_no_window_rather_than_a_guessed_centre() {
    let mut selector = Selector::new(Some(ScanBand::Two));
    let snapshot = build_snapshot(7, None);
    assert!(selector.reconcile(&snapshot, &rest_spot(None)));

    let plan = selector.plan().expect("a plan is built");
    assert!(plan.windows.is_empty());
    assert_eq!(plan.stats.unpriced_underlyings, 1);
    assert_eq!(plan.stats.eligible_underlyings, 0);
}

#[test]
fn a_book_outside_the_active_generation_is_not_eligible() {
    let mut snapshot = build_snapshot(7, None);
    for contract in &mut snapshot.contracts {
        contract.book_live = false;
    }
    let mut selector = Selector::new(Some(ScanBand::Two));
    assert!(selector.reconcile(&snapshot, &rest_spot(Some(4 * STEP))));

    let plan = selector.plan().expect("a plan is built");
    assert!(plan.windows[0].strikes.is_empty());
    assert_eq!(plan.stats.pairs, 0);
}

#[test]
fn hysteresis_holds_the_window_until_the_spot_drifts_past_sixty_five_percent_of_a_step() {
    assert!(!drifted_past_hysteresis(0, 0, STEP));
    assert!(!drifted_past_hysteresis(STEP / 2, 0, STEP));
    assert!(!drifted_past_hysteresis(STEP * 65 / 100, 0, STEP));
    assert!(drifted_past_hysteresis(STEP * 66 / 100, 0, STEP));
    assert!(drifted_past_hysteresis(-STEP, 0, STEP));
    assert!(
        !drifted_past_hysteresis(STEP, 0, 0),
        "an unusable step cannot trigger a recentre"
    );
}

#[test]
fn the_selector_recentres_on_the_rest_spot_while_the_feed_snapshot_stays_the_same() {
    let mut selector = Selector::new(Some(ScanBand::Two));
    let snapshot = build_snapshot(7, None);
    let morning = rest_spot(Some(4 * STEP));
    assert!(selector.reconcile(&snapshot, &morning));
    assert_eq!(selector.summary().rebuilds, 1);

    assert!(
        !selector.reconcile(&snapshot, &morning),
        "an unchanged snapshot and an unchanged spot must not rebuild the plan"
    );
    assert_eq!(selector.summary().rebuilds, 1);
    assert_eq!(selector.summary().recentres, 0);

    let drifted = rest_spot(Some(4 * STEP + STEP * 70 / 100));
    assert!(
        selector.reconcile(&snapshot, &drifted),
        "the main feed carries no spot (FEED-16), so the REST price alone must move the window"
    );
    assert_eq!(selector.summary().rebuilds, 2);
    assert_eq!(selector.summary().recentres, 1);
    assert_eq!(
        selector.plan().expect("a plan").windows[0].centre_units,
        5 * STEP,
        "the window is centred on the strike nearest the REST spot"
    );
}

#[test]
fn a_new_generation_rebuilds_the_plan_even_when_the_centre_has_not_moved() {
    let mut selector = Selector::new(Some(ScanBand::Two));
    let first = build_snapshot(7, None);
    assert!(selector.reconcile(&first, &rest_spot(Some(4 * STEP))));

    let mut reconnected = build_snapshot(7, None);
    reconnected.generation = 2;
    assert!(
        selector.reconcile(&reconnected, &rest_spot(Some(4 * STEP))),
        "a reconnect invalidates the previous connection's plan"
    );
    assert_eq!(selector.plan().expect("a plan").generation, 2);
}

#[test]
fn a_strike_whose_book_arrives_after_the_plan_is_admitted_on_the_next_pass() {
    let mut connecting = build_snapshot(7, None);
    for contract in &mut connecting.contracts {
        contract.book_live = false;
    }
    let mut selector = Selector::new(Some(ScanBand::Two));
    assert!(selector.reconcile(&connecting, &rest_spot(Some(4 * STEP))));
    assert!(
        selector.plan().expect("a plan").windows[0]
            .strikes
            .is_empty()
    );

    let filled = build_snapshot(7, None);

    assert!(
        selector.reconcile(&filled, &rest_spot(Some(4 * STEP))),
        "books arriving after the first pass of a connection must reach the window"
    );
    let plan = selector.plan().expect("a plan");
    assert_eq!(plan.windows[0].strikes.len(), 5);
    assert_eq!(plan.stats.pairs, 10);
    assert_eq!(
        selector.summary().recentres,
        0,
        "the centre did not move, so this is not a recentre"
    );
}
