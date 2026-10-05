use std::sync::Arc;

use super::execution::{ExecutionView, ModeView, ResidualBoxView, held};
use super::views::EventKind;
use super::{EngineState, rupee_string};
use crate::box_arbitrage::execution::executioner::{ExecutionReport, ExecutionStats};
use crate::box_arbitrage::execution::orders::ResidualBox;
use crate::control::Authority;
use crate::telegram::{Notice, Topic};

const EXIT_REQUEST_REFUSED: &str = "an exit by hand was refused: only an open box with no exit \
     already in flight can be closed that way, and the box was not in that state";

pub(super) const ORDER_DAY_SPENT: &str = "the day's orders are nearly spent, so a command was \
     refused rather than sent in part: an entry needs room for its own exit, an exit or unwind \
     for its four legs";

fn refusals(now: &ExecutionStats, before: &ExecutionStats) -> Vec<&'static str> {
    [
        (
            now.commands_refused_stopped,
            before.commands_refused_stopped,
            Authority::STOPPED,
        ),
        (
            now.entries_refused_draining,
            before.entries_refused_draining,
            Authority::DRAINING,
        ),
        (
            now.commands_refused_order_day,
            before.commands_refused_order_day,
            ORDER_DAY_SPENT,
        ),
        (
            now.exits_refused_request,
            before.exits_refused_request,
            EXIT_REQUEST_REFUSED,
        ),
    ]
    .into_iter()
    .filter(|(now, before, _)| now > before)
    .map(|(_, _, reason)| reason)
    .collect()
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

impl EngineState {
    pub(crate) fn execution_progress(&self, mut report: ExecutionReport) {
        let latency = &self.wire.latency;
        for (stage, micros) in report.timings.drain(..) {
            latency.record_leg(stage, micros);
        }
        for micros in report.backend.drain(..) {
            latency.record_backend(micros);
        }
        for micros in report.established.drain(..) {
            latency.record_tick_to_established(micros);
        }
        for second in report.orders_sent_seconds.drain(..) {
            self.wire.orders.note(second);
        }
        let before = (*self.wire.execution.borrow())
            .as_ref()
            .as_ref()
            .map(|previous| previous.stats)
            .unwrap_or_default();
        let faults = std::mem::take(&mut report.faults);
        for fault in &faults {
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
            self.note(
                EventKind::Problem,
                format!("the executioner could not finish a command: {fault}"),
            );
        }
        if report.stats.commands_refused_order_day > before.commands_refused_order_day {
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
        for reason in refusals(&report.stats, &before) {
            self.note(EventKind::Problem, reason);
        }
        self.wire.reported();
        self.wire.execution.send_replace(Arc::new(Some(report)));
        self.execution_signal.notify_one();
    }
}

pub(super) fn fill(view: &mut ExecutionView, report: &ExecutionReport) {
    let stats = &report.stats;
    view.mode = stats.mode.label();
    view.residual = residual_rows(&report.residual);
    view.open = held(&report.open);
    view.unresolved = held(&report.unresolved);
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
    view.requotes = stats.requotes;
    view.requotes_finishing = stats.requotes_finishing;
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
    view.entries_refused_unsettled = stats.entries_refused_unsettled;
    view.entries_refused_stock_option = stats.entries_refused_stock_option;
    view.entries_refused_order_window = stats.entries_refused_order_window;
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
    view.exit_requested = report.exit_requested.clone();
    view.failures = stats.failures;
    view.open_boxes = stats.open_boxes;
    view.unresolved_boxes = stats.unresolved_boxes;
    view.committed_margin = stats.committed.map(|total| rupee_string(total.units()));
    view.paper = ModeView::of(&stats.by_mode.paper);
    view.live = ModeView::of(&stats.by_mode.live);
}
