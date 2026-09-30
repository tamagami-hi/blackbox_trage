use super::*;

use crate::box_arbitrage::execution::executioner::{ExecutionReport, ExecutionStats};
use crate::box_arbitrage::execution::recovery::HeldBox;
use crate::common::money::Money;

fn held(intent: &str) -> HeldBox {
    HeldBox {
        intent: intent.to_owned(),
        state: "open",
        margin: Money::ZERO,
        cached: None,
        exact: None,
        filled_units: [50; 4],
        requested_units: 50,
    }
}

fn report(open: Vec<HeldBox>) -> ExecutionReport {
    ExecutionReport {
        stats: ExecutionStats::default(),
        residual: Vec::new(),
        open,
        unresolved: Vec::new(),
        exit_requested: Vec::new(),
        timings: Vec::new(),
        backend: Vec::new(),
        established: Vec::new(),
        faults: Vec::new(),
        orders_sent_seconds: Vec::new(),
    }
}

#[test]
fn progress_replaces_the_boxes_recovery_published_rather_than_leaving_them() {
    let engine = EngineState::new();
    engine.execution_recovered(&Recovery {
        day: "2026-09-24".to_owned(),
        open: vec![held("recovered")],
        ..Recovery::default()
    });
    assert_eq!(engine.snapshot().execution.open.len(), 1);

    engine.execution_progress(report(Vec::new()));

    assert!(
        engine.snapshot().execution.open.is_empty(),
        "a box that settled after recovery must not stay listed as open"
    );

    engine.execution_progress(report(vec![held("later")]));
    let open = engine.snapshot().execution.open;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].intent, "later");
}

#[test]
fn with_more_boxes_than_the_view_holds_the_newest_eight_are_kept_newest_first() {
    let engine = EngineState::new();
    let opened: Vec<HeldBox> = (1..=10)
        .map(|sequence| held(&format!("2026-09-28-{sequence:06}")))
        .collect();

    engine.execution_progress(ExecutionReport {
        open: opened,
        stats: ExecutionStats {
            open_boxes: 10,
            ..ExecutionStats::default()
        },
        ..report(Vec::new())
    });

    let view = engine.snapshot().execution;
    assert_eq!(view.open_boxes, 10, "the count is the whole book");
    let shown: Vec<&str> = view.open.iter().map(|row| row.intent.as_str()).collect();
    assert_eq!(
        shown,
        vec![
            "2026-09-28-000010",
            "2026-09-28-000009",
            "2026-09-28-000008",
            "2026-09-28-000007",
            "2026-09-28-000006",
            "2026-09-28-000005",
            "2026-09-28-000004",
            "2026-09-28-000003",
        ],
        "the two dropped boxes are the oldest, and the newest leads"
    );
}
