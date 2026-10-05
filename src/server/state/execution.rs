use std::sync::Arc;

use serde::Serialize;

use super::views::EventKind;
use super::{EngineState, rupee_string};
use crate::box_arbitrage::execution::line::{CommandLine, Sent, UpdateLine};
use crate::box_arbitrage::execution::orders::Command;
use crate::box_arbitrage::execution::recovery::{HeldBox, Recovery};
use crate::box_arbitrage::execution::tally::ModeTally;
use crate::control::Authority;
use crate::dhan::orders::updates::OrderUpdate;
use crate::telegram::{Notice, Topic};

const PUBLISHED_HELD_BOXES: usize = 8;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct HeldBoxView {
    pub(crate) intent: String,
    pub(crate) state: &'static str,
    pub(crate) margin_held: String,
    pub(crate) margin_cached: Option<String>,
    pub(crate) margin_exact: Option<String>,
    pub(crate) filled_units: Vec<u32>,
    pub(crate) requested_units: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ResidualBoxView {
    pub(crate) intent: String,
    pub(crate) residual_units: Vec<u32>,
    pub(crate) requested: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ModeView {
    pub(crate) sent: usize,
    pub(crate) established: usize,
    pub(crate) settled: usize,
    pub(crate) aborted: usize,
    pub(crate) unwound: usize,
    pub(crate) open: usize,
    pub(crate) realised_gains: Option<String>,
    pub(crate) realised_losses: Option<String>,
    pub(crate) realised_net: Option<String>,
}

impl ModeView {
    pub(crate) fn of(tally: &ModeTally) -> Self {
        let ledger = tally.realised;
        Self {
            sent: tally.sent,
            established: tally.established,
            settled: tally.settled,
            aborted: tally.aborted,
            unwound: tally.unwound,
            open: tally.open,
            realised_gains: ledger.map(|ledger| rupee_string(ledger.realised_gains.units())),
            realised_losses: ledger.map(|ledger| rupee_string(ledger.realised_losses.units())),
            realised_net: ledger
                .and_then(|ledger| ledger.realised_gains.sub(ledger.realised_losses))
                .map(|net| rupee_string(net.units())),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ExecutionView {
    pub(crate) recovered: bool,
    pub(crate) recovery_failed: Option<String>,
    pub(crate) mode: &'static str,
    pub(crate) day: Option<String>,
    pub(crate) journal_records: usize,
    pub(crate) torn_tail: Option<String>,
    pub(crate) discarded_bytes: u64,
    pub(crate) committed_margin: Option<String>,
    pub(crate) paper: ModeView,
    pub(crate) live: ModeView,
    pub(crate) entries_accepted: u64,
    pub(crate) entries_established: u64,
    pub(crate) entries_aborted: u64,
    pub(crate) entries_missed: u64,
    pub(crate) fastest_round_trip_ms: Option<i64>,
    pub(crate) margin_gap: super::gaps::GapView,
    pub(crate) entries_refused_duplicate: u64,
    pub(crate) entries_refused_unsettled: u64,
    pub(crate) entries_refused_stock_option: u64,
    pub(crate) entries_refused_order_window: u64,
    pub(crate) entries_refused_exact_margin: u64,
    pub(crate) entries_refused_quote: u64,
    pub(crate) entries_unquoted: u64,
    pub(crate) entries_margin_unmeasured: u64,
    pub(crate) exits_refused_quote: u64,
    pub(crate) exits_unquoted: u64,
    pub(crate) exits_accepted: u64,
    pub(crate) exits_settled: u64,
    pub(crate) exits_refused_unknown: u64,
    pub(crate) exits_requested: u64,
    pub(crate) exits_refused_request: u64,
    pub(crate) failures: u64,
    pub(crate) unwinds_requested: u64,
    pub(crate) unwinds_accepted: u64,
    pub(crate) unwinds_flattened: u64,
    pub(crate) unwinds_refused_unknown: u64,
    pub(crate) commands_refused_stopped: u64,
    pub(crate) entries_refused_draining: u64,
    pub(crate) commands_refused_order_day: u64,
    pub(crate) orders_today: u64,
    pub(crate) orders_busiest_second: u64,
    pub(crate) open_boxes: usize,
    pub(crate) unresolved_boxes: usize,
    pub(crate) awaiting_unwind: usize,
    pub(crate) broker_updates: u64,
    pub(crate) broker_updates_unmatched: u64,
    pub(crate) broker_conflicts: u64,
    pub(crate) status_reads: u64,
    pub(crate) rewinds: u64,
    pub(crate) rewinds_fail_safe: u64,
    pub(crate) retries: u64,
    pub(crate) retries_stale: u64,
    pub(crate) retries_wound_down: u64,
    pub(crate) retries_paused: u64,
    pub(crate) requotes: u64,
    pub(crate) requotes_finishing: u64,
    pub(crate) open: Vec<HeldBoxView>,
    pub(crate) unresolved: Vec<HeldBoxView>,
    pub(crate) residual: Vec<ResidualBoxView>,
    pub(crate) exit_requested: Vec<String>,
    pub(crate) funds: super::funds::FundsView,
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
            open_boxes: recovery.open.len(),
            unresolved_boxes: recovery.unresolved.len(),
            open: held(&recovery.open),
            unresolved: held(&recovery.unresolved),
            ..ExecutionView::default()
        };
        let announcement = recovery.describe();
        self.wire.execution.send_replace(Arc::new(None));
        let carries_risk =
            !recovery.unresolved.is_empty() || recovery.torn_tail.is_some() || recovery.carried > 0;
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
        if self.sender.borrow().execution.recovery_failed.as_ref() != Some(&detail) {
            Notice::problem(
                Topic::Execution,
                "the execution journal will not replay, so nothing can be traded today",
            )
            .fact("day", day)
            .error(detail.clone())
            .next(
                "the engine retries with backoff and refuses to guess; open boxes in that journal \
                 stay unknown until it replays",
            )
            .send();
        }
        let day = day.to_owned();
        self.wire.execution.send_replace(Arc::new(None));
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

pub(super) fn held(boxes: &[HeldBox]) -> Vec<HeldBoxView> {
    let mut newest: Vec<&HeldBox> = boxes.iter().collect();
    newest.sort_by(|left, right| right.intent.cmp(&left.intent));
    newest
        .into_iter()
        .take(PUBLISHED_HELD_BOXES)
        .map(|record| HeldBoxView {
            intent: record.intent.clone(),
            state: record.state,
            margin_held: rupee_string(record.margin.units()),
            margin_cached: record.cached.map(|amount| rupee_string(amount.units())),
            margin_exact: record.exact.map(|amount| rupee_string(amount.units())),
            filled_units: record.filled_units.to_vec(),
            requested_units: record.requested_units,
        })
        .collect()
}

impl EngineState {
    pub(crate) fn attach_execution(&self, commands: CommandLine, updates: UpdateLine) {
        if let Ok(mut held) = self.execution_commands.lock() {
            *held = Some(commands);
        }
        if let Ok(mut held) = self.execution_updates.lock() {
            *held = Some(updates);
        }
    }

    pub(crate) fn request_unwind(&self, intent: &str) -> Result<(), String> {
        let authority = *self.authority.borrow();
        if authority.killed {
            return Err(Authority::KILLED.to_owned());
        }
        self.send_command(Command::RequestUnwind(Arc::from(intent)))
    }

    pub(crate) fn request_exit(&self, intent: &str) -> Result<(), String> {
        let authority = *self.authority.borrow();
        if authority.killed {
            return Err(Authority::KILLED.to_owned());
        }
        if (*self.wire.execution.borrow())
            .as_ref()
            .as_ref()
            .is_some_and(|report| report.exit_requested.iter().any(|held| held == intent))
        {
            return Err("an exit for that box is already requested".to_owned());
        }
        self.send_command(Command::RequestExit(Arc::from(intent)))
    }

    pub(crate) fn forward_update(&self, update: OrderUpdate) -> Result<(), String> {
        let updates = self
            .execution_updates
            .lock()
            .ok()
            .and_then(|held| held.clone())
            .ok_or_else(|| "no execution owner is running yet".to_owned())?;
        updates.send(update)
    }

    fn send_command(&self, command: Command) -> Result<(), String> {
        let sender = self
            .execution_commands
            .lock()
            .ok()
            .and_then(|held| held.clone())
            .ok_or_else(|| "no execution owner is running yet".to_owned())?;
        match sender.send(command) {
            Sent::Queued(_) => Ok(()),
            Sent::Full => Err("the executioner's queue is full; ask again in a moment".to_owned()),
            Sent::Closed => Err("the executioner has stopped taking commands".to_owned()),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/execution.rs"]
mod tests;
