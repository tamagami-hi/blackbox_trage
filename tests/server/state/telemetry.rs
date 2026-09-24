use super::*;
use crate::control::profiles::{MarginSettings, MarginSource};
use crate::margin::budget::{Ledger, effective};

fn budget() -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: 10_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: false,
            decrease_with_realised_loss: false,
        },
        Ledger::default(),
        None,
    )
}

fn report(engine: &EngineState, stats: WatcherStats) {
    engine.watcher_evaluated(
        Arm::DepthAware,
        stats,
        SelectorSummary::default(),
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
        selector_us: Some(30),
        ..WatcherStats::default()
    };
    report(&engine, ran);
    let stopped = WatcherStats {
        evaluation_us: None,
        selector_us: None,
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
    assert_eq!(view.selector_pass.samples, 1);
    assert_eq!(view.selector_pass.last.value, Some(30));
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
