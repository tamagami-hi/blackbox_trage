use serde::Serialize;

use super::EngineState;
use super::views::EventKind;
use crate::telegram::{Notice, Topic};

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CollectorView {
    pub(crate) runs: u64,
    pub(crate) day: Option<String>,
    pub(crate) database_configured: bool,
    pub(crate) journal_records: usize,
    pub(crate) projected_records: usize,
    pub(crate) projections: u64,
    pub(crate) rows_written: u64,
    pub(crate) projected_at_ms: Option<i64>,
    pub(crate) projection_error: Option<String>,
    pub(crate) notified_seq: u64,
    pub(crate) notices_sent: u64,
    pub(crate) notice_error: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) enum Projected {
    Disabled,
    Written { records: usize, rows: u64 },
    Failed(String),
}

#[derive(Clone, Debug)]
pub(crate) struct CollectorRun {
    pub(crate) day: String,
    pub(crate) journal_records: usize,
    pub(crate) projected: Projected,
    pub(crate) notified_seq: u64,
    pub(crate) notices_sent: u64,
    pub(crate) notice_error: Option<String>,
}

fn changed(before: Option<&String>, now: Option<&String>) -> bool {
    before != now
}

impl EngineState {
    pub(crate) fn collector_ran(&self, run: CollectorRun) {
        if let Projected::Failed(detail) = &run.projected
            && changed(
                self.sender.borrow().collector.projection_error.as_ref(),
                Some(detail),
            )
        {
            Notice::problem(
                Topic::Collector,
                "the collector could not project a trading day into PostgreSQL",
            )
            .fact("day", &run.day)
            .error(detail.clone())
            .next(
                "the journal stays the source of truth; the sweep retries every day still behind \
                 and nothing is lost",
            )
            .send();
        }
        self.update(move |snapshot, now| {
            let failure = match &run.projected {
                Projected::Failed(detail) => Some(detail.clone()),
                _ => None,
            };
            if changed(
                snapshot.collector.projection_error.as_ref(),
                failure.as_ref(),
            ) && let Some(detail) = &failure
            {
                snapshot.record(
                    EventKind::Problem,
                    format!("the collector could not project {}: {detail}", run.day),
                    now,
                );
            }
            if changed(
                snapshot.collector.notice_error.as_ref(),
                run.notice_error.as_ref(),
            ) && let Some(detail) = &run.notice_error
            {
                snapshot.record(
                    EventKind::Problem,
                    format!("a trade notification is held for retry: {detail}"),
                    now,
                );
            }
            let view = &mut snapshot.collector;
            view.runs += 1;
            view.day = Some(run.day.clone());
            view.journal_records = run.journal_records;
            view.notified_seq = run.notified_seq;
            view.notices_sent += run.notices_sent;
            view.notice_error = run.notice_error.clone();
            match &run.projected {
                Projected::Disabled => {
                    view.database_configured = false;
                    view.projection_error = None;
                }
                Projected::Written { records, rows } => {
                    view.database_configured = true;
                    view.projected_records = *records;
                    view.projections += 1;
                    view.rows_written += rows;
                    view.projected_at_ms = Some(now);
                    view.projection_error = None;
                }
                Projected::Failed(detail) => {
                    view.database_configured = true;
                    view.projection_error = Some(detail.clone());
                }
            }
        });
    }

    pub(crate) async fn wait_for_execution_change(&self) {
        self.execution_signal.notified().await;
    }
}
