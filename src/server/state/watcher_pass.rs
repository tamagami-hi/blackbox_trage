use std::sync::Arc;

use crate::box_arbitrage::margin::admission::Blocked;
use crate::box_arbitrage::margin::budget::Budget;
use crate::box_arbitrage::watcher::evaluator::Evaluation;
use crate::box_arbitrage::watcher::scheduler::WatcherStats;
use crate::box_arbitrage::watcher::summaries::Arm;
use crate::common::depth::SideSummary;
use crate::common::money::{Money, format_rupees};

use super::views::{ExitSignalView, MarksView, ProposalView, WatcherView};
use super::{EngineState, PUBLISHED_PROPOSALS, now_millis, rupee_string};

const LIVE_NEEDS_DEPTH: &str = "live trading enters only on the depth-aware arm: this profile \
     prices every leg at the best quote alone, which cannot size a live limit order";
const HELD_OVERNIGHT: &str = "the session is ending and the profile carries boxes overnight, so \
     open boxes are held for the next session; a box expiring today is closed, never carried \
     past its expiry";

#[derive(Debug)]
pub(crate) struct WatcherPass {
    pub(crate) at_ms: i64,
    pub(crate) number: u64,
    pub(crate) arm: Arm,
    pub(crate) stats: WatcherStats,
    pub(crate) budget: Budget,
    pub(crate) committed: Option<Money>,
    pub(crate) evaluation: Evaluation,
}

#[derive(Debug)]
pub(crate) enum WatcherReport {
    Idle,
    Unconfigured { number: u64, reason: String },
    Passed(Box<WatcherPass>),
}

impl WatcherReport {
    pub(crate) const fn number(&self) -> Option<u64> {
        match self {
            Self::Idle => None,
            Self::Unconfigured { number, .. } => Some(*number),
            Self::Passed(pass) => Some(pass.number),
        }
    }
}

impl EngineState {
    pub(crate) fn watcher_unconfigured(&self, reason: &str) {
        self.defer(|snapshot| snapshot.margin_failure = None);
        let number = self.wire.next_pass();
        self.wire
            .watcher
            .send_replace(Arc::new(WatcherReport::Unconfigured {
                number,
                reason: format!("{reason}, so no box is evaluated"),
            }));
    }

    pub(crate) fn watcher_evaluated(
        &self,
        arm: Arm,
        stats: WatcherStats,
        mut evaluation: Evaluation,
        budget: Budget,
        committed: Option<Money>,
    ) {
        let latency = &self.wire.latency;
        if let Some(micros) = stats.evaluation_us {
            latency.record_universe_scan(micros);
        }
        for micros in &evaluation.signalled_us {
            latency.record_tick_to_signal(*micros);
        }
        let at_ms = now_millis();
        if !evaluation.missed.is_empty() {
            self.wire
                .sighted(at_ms, std::mem::take(&mut evaluation.missed));
        }
        let number = self.wire.next_pass();
        self.wire
            .watcher
            .send_replace(Arc::new(WatcherReport::Passed(Box::new(WatcherPass {
                at_ms,
                number,
                arm,
                stats,
                budget,
                committed,
                evaluation,
            }))));
    }
}

fn proposals(evaluation: &Evaluation) -> Vec<ProposalView> {
    evaluation
        .proposals
        .iter()
        .take(PUBLISHED_PROPOSALS)
        .map(|candidate| ProposalView {
            box_id: candidate.box_id(),
            direction: candidate.direction.label(),
            quantity: candidate.quantity.units(),
            gross_edge: format_rupees(candidate.economics.gross_edge),
            expected_net: format_rupees(candidate.economics.expected_net),
            entry_charges: format_rupees(candidate.economics.entry_charges),
            levels_used: candidate
                .legs
                .iter()
                .map(SideSummary::levels_used)
                .collect(),
            contract_ids: candidate.contract_ids.to_vec(),
            margin_required: format_rupees(candidate.margin_required),
            rate_card_version: candidate.rate_card_version.label(),
        })
        .collect()
}

fn exits(evaluation: &Evaluation) -> Vec<ExitSignalView> {
    evaluation
        .exits
        .iter()
        .take(PUBLISHED_PROPOSALS)
        .map(|signal| ExitSignalView {
            intent: signal.intent.to_string(),
            reason: signal.reason.label(),
            net_pnl: format_rupees(signal.net_pnl),
            realisable_net: format_rupees(signal.realisable_net),
            remaining_edge: format_rupees(signal.remaining_edge),
        })
        .collect()
}

pub(super) fn watcher_view(
    pass: &WatcherPass,
    margin_failure: Option<String>,
    now_ms: i64,
) -> WatcherView {
    let WatcherPass {
        arm,
        stats,
        budget,
        committed,
        evaluation,
        ..
    } = pass;
    WatcherView {
        configured: true,
        unconfigured_reason: None,
        authorising_arm: arm.label(),
        heartbeat_ms: stats.heartbeat_ms,
        evaluations: stats.evaluations,
        last_sequence: evaluation.snapshot_sequence,
        last_scan_us: stats.last_scan_us,
        proposals: stats.proposals,
        touch_evaluated: stats.touch.evaluated,
        touch_qualified: stats.touch.qualified,
        touch_unpriced: stats.touch.unpriced,
        touch_best_net: stats.touch.best_net_units.map(rupee_string),
        depth_evaluated: stats.depth.evaluated,
        depth_qualified: stats.depth.qualified,
        depth_unpriced: stats.depth.unpriced,
        depth_best_net: stats.depth.best_net_units.map(rupee_string),
        open_boxes: stats.monitor.monitored,
        generation: evaluation.generation,
        admitted: stats.admission.admitted,
        margin_unknown: stats.admission.margin_unknown,
        margin_pending: stats.admission.margin_pending,
        insufficient_headroom: stats.admission.insufficient_headroom,
        exact_above_headroom: stats.admission.exact_above_headroom,
        entries_stopped: stats.admission.entries_stopped || stats.live_needs_depth,
        entries_stopped_reason: if stats.live_needs_depth {
            Some(LIVE_NEEDS_DEPTH)
        } else {
            stats
                .admission
                .entries_stopped
                .then_some(Blocked::NoAuthoritativeBudget.label())
        },
        margin_keys: stats.margin.keys,
        margin_measured: stats.margin.measured,
        margin_stale: stats.margin.stale,
        margin_failed: stats.margin.failed,
        margin_unmeasured: stats.margin.unmeasured(),
        margin_oldest_ms: stats.margin.oldest_ms,
        margin_last_failure: margin_failure,
        run_state: stats.run_state.label(),
        run_state_detail: if stats.held_overnight > 0 {
            Some(HELD_OVERNIGHT)
        } else {
            stats.run_state.detail()
        },
        base_budget: format_rupees(budget.base),
        effective_budget: format_rupees(budget.effective),
        authoritative_budget: budget.authoritative().map(format_rupees),
        committed_margin: committed.map(format_rupees),
        reserved_this_pass: format_rupees(stats.reserved_this_pass),
        in_flight_entries: stats.in_flight_entries,
        in_flight_exits: stats.in_flight_exits,
        in_flight_unwinds: stats.in_flight_unwinds,
        in_flight_margin: stats.in_flight_margin.map(format_rupees),
        duplicate_in_flight: stats.duplication.in_flight,
        duplicate_underlying_held: stats.duplication.underlying_held,
        duplicate_pair_taken: stats.duplication.pair_taken,
        duplicate_refuted: stats.duplication.refuted,
        exits_held: stats.exits_held,
        exits_refuted: stats.exits_refuted,
        depth_thinned: stats.depth.thinned,
        deep_passed: evaluation.deep.passed,
        deep_awaiting: evaluation.deep.waiting,
        deep_short: evaluation.deep.short,
        depth_pad_percent: stats.depth_pad_percent,
        minimum_hold_ms: stats.minimum_hold_ms,
        exits_waiting_hold: stats.exits_waiting_hold,
        exits_deferred_by_hold: stats.exits_deferred_by_hold,
        exits_awaiting_prequote: stats.monitor.awaiting_prequote,
        promotions_waiting: stats.promotions.waiting,
        promotions_promoted: stats.promotions.promoted,
        promotions_refused: stats.promotions.refused,
        commands_dropped: stats.commands_dropped,
        past_close_by: stats.past_close_by,
        past_entries_stop: stats.past_entries_stop,
        held_overnight: stats.held_overnight,
        expiring_open: stats.expiring_open,
        entries_after_entry_stop: stats.entries_after_entry_stop,
        revision: stats.revision,
        budget_since_ms: stats.budget_since_ms.filter(|since| *since != i64::MIN),
        budget_realised_gains: stats
            .budget_realised
            .map(|ledger| format_rupees(ledger.realised_gains)),
        budget_realised_losses: stats
            .budget_realised
            .map(|ledger| format_rupees(ledger.realised_losses)),
        proposals_detail: proposals(evaluation),
        exits_detail: exits(evaluation),
        marks: MarksView::of(&evaluation.marks, now_ms),
    }
}
