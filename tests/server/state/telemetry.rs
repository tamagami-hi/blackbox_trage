use super::*;
use crate::box_arbitrage::margin::budget::{Ledger, effective};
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
        &Evaluation::default(),
        budget(),
        None,
    );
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

    let view = engine.snapshot().latency.view();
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
    let view = snapshot.latency.view();
    assert_eq!(view.selector_pass.samples, 2);
    assert_eq!(view.selector_pass.last.value, Some(40));
    assert_eq!(snapshot.evaluation.band, "±2");
    assert_eq!(snapshot.evaluation.selector_rebuilds, 3);
}

#[test]
fn a_margin_round_trip_lands_in_its_own_row() {
    let engine = EngineState::new();
    engine.margin_call_measured(61_000);

    let view = engine.snapshot().latency.view();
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
            &outcome,
            budget(),
            None,
        );
    }
    let missed = engine.snapshot().missed;
    assert_eq!(missed.distinct, 1);
    assert_eq!(missed.recent[0].depth_net.as_deref(), Some("-40.00"));

    engine.session_reset("2026-09-24");
    assert_eq!(engine.snapshot().missed.distinct, 0);
    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats::default(),
        &outcome,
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
        &outcome,
        budget(),
        None,
    );
    engine.execution_progress(
        &crate::box_arbitrage::execution::executioner::ExecutionReport {
            established: vec![41_000],
            ..crate::box_arbitrage::execution::executioner::ExecutionReport::default()
        },
    );

    let view = engine.snapshot().latency.view();
    assert_eq!(view.tick_to_signal.samples, 2);
    assert_eq!(view.tick_to_signal.last.value, Some(910));
    assert_eq!(view.tick_to_established.last.value, Some(41_000));
    assert_eq!(view.backend.samples, 0);
}
