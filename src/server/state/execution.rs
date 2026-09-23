use serde::Serialize;

use super::views::EventKind;
use super::{EngineState, rupee_string};
use crate::execution::holdings::{HeldBox, Recovery};

const PUBLISHED_HELD_BOXES: usize = 8;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct HeldBoxView {
    pub(crate) intent: String,
    pub(crate) state: &'static str,
    pub(crate) margin_held: String,
    pub(crate) filled_units: Vec<u32>,
    pub(crate) requested_units: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ExecutionView {
    pub(crate) recovered: bool,
    pub(crate) recovery_failed: Option<String>,
    pub(crate) day: Option<String>,
    pub(crate) journal_records: usize,
    pub(crate) torn_tail: Option<String>,
    pub(crate) discarded_bytes: u64,
    pub(crate) committed_margin: Option<String>,
    pub(crate) open: Vec<HeldBoxView>,
    pub(crate) unresolved: Vec<HeldBoxView>,
}

impl EngineState {
    pub(crate) fn execution_recovered(&self, recovery: &Recovery) {
        let view = ExecutionView {
            recovered: true,
            recovery_failed: None,
            day: Some(recovery.day.clone()),
            journal_records: recovery.records,
            torn_tail: recovery.torn_tail.clone(),
            discarded_bytes: recovery.discarded_bytes,
            committed_margin: recovery.committed.map(|total| rupee_string(total.units())),
            open: held(&recovery.open),
            unresolved: held(&recovery.unresolved),
        };
        let announcement = recovery.describe();
        let carries_risk = !recovery.unresolved.is_empty() || recovery.torn_tail.is_some();
        self.update(move |snapshot, now| {
            snapshot.execution = view.clone();
            if carries_risk {
                snapshot.record(EventKind::Problem, announcement.clone(), now);
            } else if view.journal_records > 0 {
                snapshot.record(EventKind::Execution, announcement.clone(), now);
            }
        });
    }

    pub(crate) fn execution_unrecoverable(&self, day: &str, detail: String) {
        let day = day.to_owned();
        self.update(move |snapshot, now| {
            snapshot.execution = ExecutionView {
                recovered: false,
                recovery_failed: Some(detail.clone()),
                day: Some(day.clone()),
                ..ExecutionView::default()
            };
            snapshot.record(
                EventKind::Problem,
                format!("the execution journal for {day} will not replay: {detail}"),
                now,
            );
        });
    }
}

fn held(boxes: &[HeldBox]) -> Vec<HeldBoxView> {
    boxes
        .iter()
        .take(PUBLISHED_HELD_BOXES)
        .map(|record| HeldBoxView {
            intent: record.intent.clone(),
            state: record.state,
            margin_held: rupee_string(record.margin.units()),
            filled_units: record.filled_units.to_vec(),
            requested_units: record.requested_units,
        })
        .collect()
}
