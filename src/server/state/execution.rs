use std::sync::Arc;

use serde::Serialize;

use super::views::EventKind;
use super::{EngineState, rupee_string};
use crate::box_arbitrage::execution::executioner::ExecutionReport;
use crate::box_arbitrage::execution::executioner::ExecutionStats;
use crate::box_arbitrage::execution::line::{CommandLine, Sent, UpdateLine};
use crate::box_arbitrage::execution::orders::{Command, ResidualBox};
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
    pub(crate) entries_refused_duplicate: u64,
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

const EXIT_REQUEST_REFUSED: &str = "an exit by hand was refused: only an open box with no exit \
     already in flight can be closed that way, and the box was not in that state";

const ORDER_DAY_SPENT: &str = "the day's orders are nearly spent, so a command was refused rather \
     than sent in part: an entry needs room for its own exit, an exit or unwind for its four legs";

fn announce(snapshot: &mut super::Snapshot, stats: &ExecutionStats, now_ms: i64) {
    let view = &snapshot.execution;
    let refusals = [
        (
            stats.commands_refused_stopped,
            view.commands_refused_stopped,
            Authority::STOPPED,
        ),
        (
            stats.entries_refused_draining,
            view.entries_refused_draining,
            Authority::DRAINING,
        ),
        (
            stats.commands_refused_order_day,
            view.commands_refused_order_day,
            ORDER_DAY_SPENT,
        ),
        (
            stats.exits_refused_request,
            view.exits_refused_request,
            EXIT_REQUEST_REFUSED,
        ),
    ];
    let named: Vec<&'static str> = refusals
        .iter()
        .filter(|(now, before, _)| now > before)
        .map(|(_, _, reason)| *reason)
        .collect();
    for reason in named {
        snapshot.record(EventKind::Problem, reason.to_owned(), now_ms);
    }
}

fn residual_rows(boxes: &[ResidualBox]) -> Vec<ResidualBoxView> {
    boxes
        .iter()
        .map(|record| ResidualBoxView {
            intent: record.intent.to_string(),
            residual_units: record.residual_units.to_vec(),
            requested: record.requested,
        })
        .collect()
}

fn held(boxes: &[HeldBox]) -> Vec<HeldBoxView> {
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
    pub(crate) fn execution_progress(&self, report: &ExecutionReport) {
        let stats = report.stats;
        let residual = residual_rows(&report.residual);
        let exit_requested = report.exit_requested.clone();
        let open = held(&report.open);
        let unresolved = held(&report.unresolved);
        let timings = report.timings.clone();
        let backend = report.backend.clone();
        let established = report.established.clone();
        for fault in &report.faults {
            Notice::problem(
                Topic::Execution,
                "the executioner could not finish a command",
            )
            .error(fault.clone())
            .next(
                "the box stays as its journal last recorded it and nothing is inferred; check \
                     it on Trade Telemetry",
            )
            .send();
        }
        if report.stats.commands_refused_order_day
            > self.sender.borrow().execution.commands_refused_order_day
        {
            Notice::problem(
                Topic::Execution,
                "a command was refused: the day's orders are spent",
            )
            .fact("orders today", report.stats.orders_today)
            .fact("day cap", crate::metrics::limits::ORDERS_PER_DAY)
            .error(ORDER_DAY_SPENT)
            .next("nothing new is sent today; open boxes need an operator decision")
            .send();
        }
        let faults = report.faults.clone();
        let sent = report.orders_sent_seconds.clone();
        self.update(move |snapshot, now| {
            for fault in &faults {
                snapshot.record(
                    EventKind::Problem,
                    format!("the executioner could not finish a command: {fault}"),
                    now,
                );
            }
            for second in &sent {
                snapshot.limits.record_order(*second);
            }
            for (stage, micros) in &timings {
                snapshot.latency.record_leg(*stage, *micros);
            }
            for micros in &backend {
                snapshot.latency.record_backend(*micros);
            }
            for micros in &established {
                snapshot.latency.record_tick_to_established(*micros);
            }
            announce(snapshot, &stats, now);
            let view = &mut snapshot.execution;
            view.mode = stats.mode.label();
            view.residual = residual.clone();
            view.open = open.clone();
            view.unresolved = unresolved.clone();
            view.awaiting_unwind = stats.awaiting_unwind;
            view.broker_updates = stats.broker_updates;
            view.broker_updates_unmatched = stats.broker_updates_unmatched;
            view.broker_conflicts = stats.broker_conflicts;
            view.status_reads = stats.status_reads;
            view.rewinds = stats.rewinds;
            view.rewinds_fail_safe = stats.rewinds_fail_safe;
            view.retries = stats.retries;
            view.retries_stale = stats.retries_stale;
            view.retries_wound_down = stats.retries_wound_down;
            view.retries_paused = stats.retries_paused;
            view.unwinds_requested = stats.unwinds_requested;
            view.unwinds_accepted = stats.unwinds_accepted;
            view.unwinds_flattened = stats.unwinds_flattened;
            view.unwinds_refused_unknown = stats.unwinds_refused_unknown;
            view.commands_refused_stopped = stats.commands_refused_stopped;
            view.entries_refused_draining = stats.entries_refused_draining;
            view.commands_refused_order_day = stats.commands_refused_order_day;
            view.orders_today = stats.orders_today;
            view.orders_busiest_second = stats.orders_busiest_second;
            view.journal_records = stats.journal_records as usize;
            view.entries_accepted = stats.entries_accepted;
            view.entries_established = stats.entries_established;
            view.entries_aborted = stats.entries_aborted;
            view.entries_missed = stats.entries_missed;
            view.fastest_round_trip_ms = stats.fastest_round_trip_ms;
            view.entries_refused_duplicate = stats.entries_refused_duplicate;
            view.entries_refused_exact_margin = stats.entries_refused_exact_margin;
            view.entries_refused_quote = stats.entries_refused_quote;
            view.entries_unquoted = stats.entries_unquoted;
            view.entries_margin_unmeasured = stats.entries_margin_unmeasured;
            view.exits_refused_quote = stats.exits_refused_quote;
            view.exits_unquoted = stats.exits_unquoted;
            view.exits_accepted = stats.exits_accepted;
            view.exits_settled = stats.exits_settled;
            view.exits_refused_unknown = stats.exits_refused_unknown;
            view.exits_requested = stats.exits_requested;
            view.exits_refused_request = stats.exits_refused_request;
            view.exit_requested = exit_requested.clone();
            view.failures = stats.failures;
            view.open_boxes = stats.open_boxes;
            view.unresolved_boxes = stats.unresolved_boxes;
            view.committed_margin = stats.committed.map(|total| rupee_string(total.units()));
            view.paper = ModeView::of(&stats.by_mode.paper);
            view.live = ModeView::of(&stats.by_mode.live);
        });
        self.execution_signal.notify_one();
    }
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
        if self
            .sender
            .borrow()
            .execution
            .exit_requested
            .iter()
            .any(|held| held == intent)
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
