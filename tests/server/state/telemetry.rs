use super::*;
use crate::box_arbitrage::margin::budget::{Budget, Ledger, effective};
use crate::box_arbitrage::watcher::evaluator::Evaluation;
use crate::box_arbitrage::watcher::scheduler::WatcherStats;
use crate::box_arbitrage::watcher::summaries::Arm;
use crate::common::money::Money;
use crate::control::profiles::{MarginSettings, MarginSource};

fn budget() -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: 10_000_000,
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

fn report(engine: &EngineState, stats: WatcherStats) {
    engine.watcher_evaluated(
        Arm::DepthAware,
        stats,
        Evaluation::default(),
        budget(),
        None,
    );
}

fn latency(engine: &EngineState) -> crate::metrics::latency::LatencyView {
    engine
        .snapshot()
        .metrics
        .expect("the metrics are derived")
        .latency
}

#[test]
fn a_pass_that_did_not_run_adds_no_latency_sample() {
    let engine = EngineState::new();
    let ran = WatcherStats {
        last_scan_us: 700,
        evaluation_us: Some(700),
        ..WatcherStats::default()
    };
    report(&engine, ran);
    let stopped = WatcherStats {
        evaluation_us: None,
        ..ran
    };
    for _ in 0..5 {
        report(&engine, stopped);
    }

    let view = latency(&engine);
    assert_eq!(
        view.universe_scan.samples, 1,
        "a stopped engine republishes its last pass; that is not five more passes"
    );
    assert_eq!(view.universe_scan.last.value, Some(700));
    assert_eq!(
        view.selector_pass.samples, 0,
        "the selector reports its own passes; a watcher pass carries none"
    );
}

#[test]
fn each_selector_pass_lands_in_its_own_row_and_refreshes_the_window_counts() {
    let engine = EngineState::new();
    let summary = SelectorSummary {
        band: "±2",
        rebuilds: 3,
        ..SelectorSummary::default()
    };

    engine.selector_ran(summary, 30);
    engine.selector_ran(summary, 40);

    let snapshot = engine.snapshot();
    let view = snapshot
        .metrics
        .as_ref()
        .expect("the metrics are derived")
        .latency;
    assert_eq!(view.selector_pass.samples, 2);
    assert_eq!(view.selector_pass.last.value, Some(40));
    assert_eq!(snapshot.evaluation.band, "±2");
    assert_eq!(snapshot.evaluation.selector_rebuilds, 3);
}

#[test]
fn a_margin_round_trip_lands_in_its_own_row() {
    let engine = EngineState::new();
    engine.margin_call_measured(61_000);

    let view = latency(&engine);
    assert_eq!(view.margin_call.last.value, Some(61_000));
    assert_eq!(view.margin_call.samples, 1);
    assert_eq!(view.universe_scan.samples, 0);
}

#[test]
fn the_missed_count_follows_the_day_and_forgets_at_the_reset() {
    let engine = EngineState::new();
    let outcome = Evaluation {
        missed: vec![crate::box_arbitrage::watcher::evaluator::MissedBox {
            box_id: "NIFTY|2026-10-29|2400000000|2450000000|long".to_owned(),
            touch_net: Money::from_rupees(310),
            depth_net: Some(Money::from_rupees(-40)),
        }],
        ..Evaluation::default()
    };
    for _ in 0..3 {
        engine.watcher_evaluated(
            Arm::DepthAware,
            WatcherStats::default(),
            outcome.clone(),
            budget(),
            None,
        );
    }
    let missed = engine.snapshot().missed;
    assert_eq!(missed.distinct, 1);
    assert_eq!(missed.recent[0].depth_net.as_deref(), Some("-40.00"));

    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats::default(),
        outcome.clone(),
        budget(),
        None,
    );
    engine.session_reset("2026-09-24");
    assert_eq!(
        engine.snapshot().missed.distinct,
        0,
        "a sighting still queued at the reset belongs to the day that ended"
    );
    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats::default(),
        outcome.clone(),
        budget(),
        None,
    );
    assert_eq!(
        engine.snapshot().missed.distinct,
        1,
        "a new day counts the same box again"
    );
}

#[test]
fn both_end_to_end_rows_land_in_their_own_rings() {
    let engine = EngineState::new();
    let outcome = Evaluation {
        signalled_us: vec![830, 910],
        ..Evaluation::default()
    };
    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats::default(),
        outcome.clone(),
        budget(),
        None,
    );
    engine.execution_progress(
        crate::box_arbitrage::execution::executioner::ExecutionReport {
            established: vec![41_000],
            ..crate::box_arbitrage::execution::executioner::ExecutionReport::default()
        },
    );

    let view = latency(&engine);
    assert_eq!(view.tick_to_signal.samples, 2);
    assert_eq!(view.tick_to_signal.last.value, Some(910));
    assert_eq!(view.tick_to_established.last.value, Some(41_000));
    assert_eq!(view.backend.samples, 0);
}

fn detection() -> crate::box_arbitrage::watcher::evaluator::Detection {
    use crate::box_arbitrage::strategy::box_math::Direction;
    use crate::box_arbitrage::watcher::evaluator::Qualifying;
    use crate::common::money::Quantity;

    crate::box_arbitrage::watcher::evaluator::Detection {
        symbol: std::sync::Arc::from("NIFTY"),
        expiry: std::sync::Arc::from("2026-09-30"),
        qualified: 2,
        best_net: Money::from_rupees(310),
        gross_edge: Money::from_rupees(620),
        margin_required: Money::from_rupees(45_000),
        quantity: Quantity::from_lots(75, 1).expect("a usable quantity"),
        lower_strike_units: 2_400_000_000,
        upper_strike_units: 2_450_000_000,
        direction: Direction::Long,
        entry_gate: Money::from_rupees(300),
        status: Qualifying::Proposed,
    }
}

#[test]
fn a_pass_that_qualifies_nothing_empties_the_table_and_says_why() {
    let engine = EngineState::new();
    let detected = Evaluation {
        detected: vec![detection()],
        ..Evaluation::default()
    };
    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats::default(),
        detected,
        budget(),
        None,
    );
    let qualifying = engine.snapshot().opportunities;
    assert_eq!(qualifying.rows.len(), 1);
    assert_eq!(qualifying.rows[0].status, "proposed");
    assert!(qualifying.empty_reason.is_none());

    let mut blocked = WatcherStats::default();
    blocked.admission.insufficient_headroom = 3;
    engine.watcher_evaluated(
        Arm::DepthAware,
        blocked,
        Evaluation::default(),
        budget(),
        Some(Money::from_rupees(187_999)),
    );

    let view = engine.snapshot().opportunities;
    assert!(
        view.rows.is_empty(),
        "the table holds the current pass only: a pass that detects nothing clears it"
    );
    assert!(
        view.empty_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Margin Sense")),
        "{:?}",
        view.empty_reason
    );
}

#[test]
fn an_unconfigured_watcher_says_no_profile_is_evaluating() {
    let engine = EngineState::new();
    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats::default(),
        Evaluation {
            detected: vec![detection()],
            ..Evaluation::default()
        },
        budget(),
        None,
    );
    engine.watcher_unconfigured("no profile is applied");

    let view = engine.snapshot().opportunities;
    assert!(view.rows.is_empty());
    assert_eq!(
        view.empty_reason.as_deref(),
        Some("no profile is applied, so no box is evaluated")
    );
}

#[test]
fn every_recovery_is_measured_from_the_loss_to_the_first_frame_on_the_new_connection() {
    let engine = EngineState::new();
    engine.feed_connected();
    engine.feed_frame(64, Coverage::default(), &[], None, 0);
    assert_eq!(
        engine.snapshot().feed.recoveries,
        0,
        "nothing was lost, so nothing recovered"
    );

    engine.feed_disconnected("the Dhan feed socket ended");
    let lost_at = engine.snapshot().feed.lost_at_ms;
    assert!(lost_at.is_some(), "the loss is stamped so it can be timed");

    engine.feed_recovering();
    assert!(
        engine.snapshot().feed.retrying,
        "the operator sees that the engine is coming back, not that it gave up"
    );
    engine.feed_connected();
    assert!(!engine.snapshot().feed.retrying);
    engine.feed_frame(64, Coverage::default(), &[], None, 0);

    let feed = engine.snapshot().feed;
    assert_eq!(feed.recoveries, 1);
    assert!(
        feed.last_recovery_ms.is_some(),
        "loss to first frame is the figure that matters, not loss to handshake"
    );
    assert_eq!(feed.last_recovery_ms, feed.slowest_recovery_ms);
    assert_eq!(
        feed.lost_at_ms, None,
        "the recovery is counted once, not on every frame after it"
    );

    engine.feed_frame(64, Coverage::default(), &[], None, 0);
    assert_eq!(engine.snapshot().feed.recoveries, 1);
}

#[test]
fn a_refusal_that_cannot_be_retried_stops_without_claiming_the_feed_is_recovering() {
    let engine = EngineState::new();
    engine.feed_connected();
    engine.feed_recovering();
    engine.feed_stopped("Dhan closed the feed with code 808: authentication failed");

    let snapshot = engine.snapshot();
    assert!(!snapshot.feed.connected);
    assert!(
        !snapshot.feed.retrying,
        "the engine has stopped retrying, and the panel must not say otherwise"
    );
    assert!(snapshot.detail.contains("808"));
}
