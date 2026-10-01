use super::*;

use std::sync::Arc;

use crate::box_arbitrage::margin::budget::{Ledger, effective};
use crate::box_arbitrage::strategy::box_math::Direction;
use crate::box_arbitrage::watcher::evaluator::Qualifying;
use crate::common::money::Quantity;
use crate::control::authority::Drain;
use crate::control::profiles::{MarginSettings, MarginSource};

fn found(symbol: &str, qualified: usize, net_rupees: i64, lower: i64) -> Detection {
    Detection {
        symbol: Arc::from(symbol),
        expiry: Arc::from("2026-09-30"),
        qualified,
        best_net: Money::from_rupees(net_rupees),
        gross_edge: Money::from_rupees(net_rupees * 2),
        margin_required: Money::from_rupees(45_000),
        quantity: Quantity::from_lots(75, 1).expect("a usable quantity"),
        lower_strike_units: lower,
        upper_strike_units: lower + 10_000_000,
        direction: Direction::Long,
        entry_gate: Money::from_rupees(700),
        status: Qualifying::Proposed,
    }
}

#[test]
fn a_pass_publishes_only_what_qualifies_on_it() {
    let mut streaks = Streaks::default();
    let view = streaks.absorb(&[found("NIFTY", 3, 150, 2_400_000_000)], 1_000);
    assert_eq!(view.qualifying, 1);
    assert_eq!(view.rows[0].qualified, 3);
    assert_eq!(view.rows[0].expected_net, "150.00");
    assert_eq!(view.rows[0].gross_edge, "300.00");
    assert_eq!(view.rows[0].margin_required, "45000.00");
    assert_eq!(view.rows[0].quantity, 75);
    assert_eq!(view.rows[0].best_box, "24000.00/24100.00");
    assert_eq!(view.rows[0].status, "proposed");

    let emptied = streaks.absorb(&[], 2_000);
    assert!(
        emptied.rows.is_empty(),
        "a pass that qualifies nothing publishes nothing, rather than the last pass's rows"
    );
    assert_eq!(emptied.qualifying, 0);
    assert_eq!(emptied.pass_at_ms, 2_000);
}

#[test]
fn a_box_that_leaves_and_returns_starts_a_new_streak() {
    let mut streaks = Streaks::default();
    streaks.absorb(&[found("NIFTY", 1, 150, 2_400_000_000)], 1_000);
    let held = streaks.absorb(&[found("NIFTY", 1, 160, 2_400_000_000)], 2_000);
    assert_eq!(
        held.rows[0].qualifying_since_ms, 1_000,
        "an unbroken streak keeps the pass it began on"
    );

    streaks.absorb(&[], 3_000);
    let again = streaks.absorb(&[found("NIFTY", 1, 170, 2_400_000_000)], 4_000);
    assert_eq!(
        again.rows[0].qualifying_since_ms, 4_000,
        "a gap of one pass ends the streak, so the row is new"
    );
}

#[test]
fn the_newest_streak_leads_and_ties_go_to_the_larger_net() {
    let mut streaks = Streaks::default();
    streaks.absorb(&[found("BANKNIFTY", 1, 200, 5_000_000_000)], 1_000);
    let view = streaks.absorb(
        &[
            found("BANKNIFTY", 1, 200, 5_000_000_000),
            found("RELIANCE", 1, 120, 280_000_000),
            found("TCS", 1, 900, 380_000_000),
        ],
        2_000,
    );

    assert_eq!(
        view.rows
            .iter()
            .map(|row| row.symbol.as_str())
            .collect::<Vec<&str>>(),
        vec!["TCS", "RELIANCE", "BANKNIFTY"],
        "the two new streaks lead, highest net first, and the older streak follows"
    );
}

#[test]
fn a_reset_forgets_every_streak() {
    let mut streaks = Streaks::default();
    streaks.absorb(&[found("NIFTY", 1, 150, 2_400_000_000)], 1_000);
    streaks.clear();
    let view = streaks.absorb(&[found("NIFTY", 1, 150, 2_400_000_000)], 2_000);
    assert_eq!(view.rows[0].qualifying_since_ms, 2_000);
}

fn budget(entered_paise: i64) -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: entered_paise,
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

#[test]
fn an_empty_pass_names_the_margin_block_with_its_headroom() {
    let mut stats = WatcherStats::default();
    stats.admission.insufficient_headroom = 4;
    let reason = empty_reason(
        &stats,
        budget(20_509_762),
        Some(Money::from_rupees(187_999)),
        Some(900),
    );

    assert!(
        reason.contains("Margin Sense"),
        "the operator is told which stage stopped the pass: {reason}"
    );
    assert!(
        reason.contains("17098.62") && reason.contains("187999.00"),
        "the headroom and what is committed are both named: {reason}"
    );
}

#[test]
fn a_pass_that_priced_boxes_is_not_blamed_on_margin_for_the_few_it_left_out() {
    let mut stats = WatcherStats::default();
    stats.admission.insufficient_headroom = 51;
    stats.depth.evaluated = 1_247;
    stats.depth.best_net_units = Some(Money::from_paise(-56_556).units());
    let reason = empty_reason(&stats, budget(29_995_001), Some(Money::ZERO), Some(900));

    assert_eq!(
        reason,
        "no box cleared the entry gate on this pass: the best expected net was -565.56; 51 boxes \
         over the headroom were not priced",
        "1,247 boxes were priced, so the gate, not Margin Sense, left the table empty"
    );
}

#[test]
fn each_block_is_named_ahead_of_the_one_it_hides() {
    let clear = WatcherStats::default();
    assert_eq!(
        empty_reason(&clear, budget(20_509_762), None, Some(900)),
        "no box cleared the entry gate on this pass"
    );

    let stale = empty_reason(&clear, budget(20_509_762), Some(Money::ZERO), Some(41_000));
    assert!(stale.starts_with("the feed is stale"), "{stale}");

    let touch = WatcherStats {
        live_needs_depth: true,
        ..clear
    };
    assert!(
        empty_reason(&touch, budget(20_509_762), None, Some(900)).contains("depth-aware arm"),
        "live trading on the touch arm is named before any margin reason"
    );

    let draining = WatcherStats {
        run_state: RunState::Draining(Drain::EntriesClosed),
        ..clear
    };
    assert!(
        empty_reason(&draining, budget(20_509_762), None, Some(900)).contains("entries are closed")
    );

    let closed = WatcherStats {
        past_entries_stop: true,
        ..clear
    };
    assert!(empty_reason(&closed, budget(20_509_762), None, Some(900)).contains("entry stop"));
}

#[test]
fn a_row_carries_its_share_of_the_gate_and_near_rows_are_counted_apart() {
    let mut streaks = Streaks::default();
    let mut close = found("PAYTM", 0, 630, 16_000_000);
    close.status = Qualifying::Near;

    let view = streaks.absorb(&[found("NIFTY", 2, 910, 24_000_000), close], 1_000);

    assert_eq!(view.qualifying, 1);
    assert_eq!(view.near, 1);
    let share = |symbol: &str| {
        view.rows
            .iter()
            .find(|row| row.symbol == symbol)
            .and_then(|row| row.share_of_gate_percent)
    };
    assert_eq!(share("NIFTY"), Some(130), "₹910 against a ₹700 gate");
    assert_eq!(
        share("PAYTM"),
        Some(90),
        "₹630 is 90% of the gate: near, not qualifying"
    );
}
