use crate::box_arbitrage::margin::admission::Blocked;
use crate::box_arbitrage::margin::budget::Budget;
use crate::box_arbitrage::strategy::selector::SelectorSummary;
use crate::box_arbitrage::watcher::evaluator::Evaluation;
use crate::box_arbitrage::watcher::scheduler::WatcherStats;
use crate::box_arbitrage::watcher::summaries::Arm;
use crate::common::depth::SideSummary;
use crate::common::money::{Money, format_rupees};
use crate::market_data::Coverage;
use crate::market_data::snapshot::PublishStats;

use crate::dhan::instruments::MAX_PER_CONNECTION;

use super::opportunities::{self, OpportunitiesView};
use super::views::{
    EventKind, ExitSignalView, MarketDataView, MarksView, Phase, PostbackOutcome, ProposalView,
    WatcherView,
};
use super::{EngineState, PUBLISHED_PROPOSALS, rupee_string, truncate};

const LIVE_NEEDS_DEPTH: &str = "live trading enters only on the depth-aware arm: this profile \
     prices every leg at the best quote alone, which cannot size a live limit order";
const HELD_OVERNIGHT: &str = "the session is ending and the profile carries boxes overnight, so \
     open boxes are held for the next session; a box expiring today is closed, never carried \
     past its expiry";

impl EngineState {
    pub(crate) fn feed_connected(&self) {
        self.update(|snapshot, now| {
            snapshot.phase = Phase::FeedConnected;
            snapshot.detail = String::new();
            snapshot.feed.connected = true;
            snapshot.feed.connects += 1;
            snapshot.feed.retrying = false;
            snapshot.record(EventKind::Feed, "feed connected", now);
        });
    }

    pub(crate) fn feed_recovering(&self) {
        self.update(|snapshot, _| snapshot.feed.retrying = true);
    }

    pub(crate) fn feed_stopped(&self, detail: &str) {
        let detail = truncate(detail);
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            snapshot.feed.retrying = false;
            snapshot.record(EventKind::Problem, detail.clone(), now);
        });
    }

    pub(crate) fn feed_not_started(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            snapshot.feed.subscribed = 0;
            snapshot.limits.clear_universe();
            snapshot.record(EventKind::Feed, format!("feed not started: {detail}"), now);
        });
    }

    pub(crate) fn feed_disconnected(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            snapshot.feed.disconnects += 1;
            snapshot.feed.subscribed = 0;
            snapshot.feed.lost_at_ms = Some(now);
            snapshot.limits.clear_universe();
            snapshot.record(EventKind::Feed, format!("feed disconnected: {detail}"), now);
        });
    }

    pub(crate) fn feed_frame(
        &self,
        bytes: usize,
        coverage: Coverage,
        sweeps: &[u64],
        frame_gap_us: Option<u64>,
        origin_ms: i64,
    ) {
        self.update(move |snapshot, now| {
            if let Some(gap) = frame_gap_us {
                snapshot.latency.record_frame_interval(gap);
            }
            for sweep in sweeps {
                snapshot.latency.record_sweep_interval(*sweep);
            }
            snapshot.feed.frames += 1;
            snapshot.feed.bytes += bytes as u64;
            snapshot.feed.last_frame_at_ms = Some(now);
            snapshot.feed.market_data.absorb(coverage, origin_ms);
            if let Some(lost_at) = snapshot.feed.lost_at_ms.take() {
                let took = now.saturating_sub(lost_at).max(0);
                snapshot.feed.recoveries += 1;
                snapshot.feed.last_recovery_ms = Some(took);
                snapshot.feed.slowest_recovery_ms =
                    Some(snapshot.feed.slowest_recovery_ms.unwrap_or(0).max(took));
                snapshot.record(
                    EventKind::Feed,
                    format!(
                        "the main feed recovered {took}ms after it was lost, counted to the first \
                         frame on the new connection"
                    ),
                    now,
                );
            }
        });
    }

    pub(crate) fn feed_snapshot(&self, publish: PublishStats) {
        self.update(move |snapshot, _| {
            let view = &mut snapshot.evaluation;
            view.captures = publish.captures;
            view.deferred_captures = publish.deferred;
            view.full_copies = publish.full_copies;
            view.buffer_allocations = publish.allocations;
            view.buffer_reclamations = publish.reclamations;
            view.idle_buffers = publish.idle_buffers;
            view.sequence = publish.last.sequence;
            view.copied_contracts = publish.last.copied_contracts;
            view.tracked_contracts = publish.last.tracked_contracts;
            view.capture_us = publish.last.capture_us;
            view.newest_update_age_us = publish.last.newest_update_age_us;
            view.frame_interval_p50_us = snapshot.latency.frame_interval_p50();
        });
    }

    pub(crate) fn watcher_unconfigured(&self, reason: &str) {
        let reason = format!("{reason}, so no box is evaluated");
        self.update(move |snapshot, _| {
            snapshot.watcher = WatcherView {
                configured: false,
                unconfigured_reason: Some(reason.clone()),
                authorising_arm: "unconfigured",
                ..WatcherView::default()
            };
            snapshot.opportunities = OpportunitiesView {
                empty_reason: Some(reason.clone()),
                ..OpportunitiesView::default()
            };
        });
    }

    pub(crate) fn watcher_evaluated(
        &self,
        arm: Arm,
        stats: WatcherStats,
        outcome: &Evaluation,
        budget: Budget,
        committed: Option<Money>,
    ) {
        let generation = outcome.generation;
        let proposals_detail: Vec<ProposalView> = outcome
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
                exit_charge_estimate: format_rupees(candidate.economics.exit_charge_estimate),
                levels_used: candidate
                    .legs
                    .iter()
                    .map(SideSummary::levels_used)
                    .collect(),
                contract_ids: candidate.contract_ids.to_vec(),
                margin_required: format_rupees(candidate.margin_required),
                rate_card_version: candidate.rate_card_version.label(),
            })
            .collect();
        let exits_detail: Vec<ExitSignalView> = outcome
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
            .collect();
        let signalled = outcome.signalled_us.clone();
        let marks = outcome.marks.clone();
        let first_seen = self
            .missed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .first_sightings(&outcome.missed, super::now_millis());
        let opportunities = self
            .opportunities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .absorb(&outcome.detected, super::now_millis());
        self.update(move |snapshot, now| {
            snapshot.missed.absorb(first_seen.clone());
            let mut qualifying = opportunities.clone();
            if qualifying.rows.is_empty() {
                qualifying.empty_reason = Some(opportunities::empty_reason(
                    &stats,
                    budget,
                    committed,
                    snapshot.feed_age_ms(now),
                ));
            }
            snapshot.opportunities = qualifying;
            if let Some(micros) = stats.evaluation_us {
                snapshot.latency.record_universe_scan(micros);
            }
            for micros in &signalled {
                snapshot.latency.record_tick_to_signal(*micros);
            }
            snapshot.watcher = WatcherView {
                configured: true,
                unconfigured_reason: None,
                authorising_arm: arm.label(),
                heartbeat_ms: stats.heartbeat_ms,
                evaluations: stats.evaluations,
                coalesced: stats.coalesced,
                heartbeats: stats.heartbeats,
                last_sequence: outcome.snapshot_sequence,
                last_scan_us: stats.last_scan_us,
                newest_update_age_us: stats.newest_update_age_us,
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
                exit_signals: stats.monitor.converged
                    + stats.monitor.captured
                    + stats.monitor.expiry
                    + stats.monitor.manual,
                generation,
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
                margin_last_failure: snapshot.watcher.margin_last_failure.clone(),
                skipped_stopped: stats.skipped_stopped,
                entries_drained: stats.entries_drained,
                run_state: stats.run_state.label(),
                run_state_detail: if stats.held_overnight > 0 {
                    Some(HELD_OVERNIGHT)
                } else {
                    stats.run_state.detail()
                },
                committed_reservations: stats.committed_reservations,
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
                deep_passed: outcome.deep.passed,
                deep_awaiting: outcome.deep.waiting,
                deep_short: outcome.deep.short,
                depth_pad_percent: stats.depth_pad_percent,
                minimum_hold_ms: stats.minimum_hold_ms,
                exits_waiting_hold: stats.exits_waiting_hold,
                exits_deferred_by_hold: stats.exits_deferred_by_hold,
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
                proposals_detail: proposals_detail.clone(),
                exits_detail: exits_detail.clone(),
                marks: MarksView::of(&marks, now),
            };
        });
    }

    pub(crate) fn margin_call_measured(&self, micros: u64) {
        self.update(move |snapshot, _| snapshot.latency.record_margin_call(micros));
    }

    pub(crate) fn quote_call_measured(&self, micros: u64, riding: bool) {
        self.update(move |snapshot, _| snapshot.latency.record_quote_call(micros, riding));
    }

    pub(crate) fn margin_failed(&self, detail: &str) {
        let detail = super::truncate(detail);
        self.update(move |snapshot, _| {
            snapshot.watcher.margin_last_failure = Some(detail.clone());
        });
    }

    pub(crate) fn selector_ran(&self, selector: SelectorSummary, micros: u64) {
        self.update(move |snapshot, _| {
            snapshot.latency.record_selector_pass(micros);
            let view = &mut snapshot.evaluation;
            view.band = selector.band;
            view.selector_rebuilds = selector.rebuilds;
            view.recentres = selector.recentres;
            view.eligible_underlyings = selector.stats.eligible_underlyings;
            view.incomplete_windows = selector.stats.incomplete_windows;
            view.unpriced_underlyings = selector.stats.unpriced_underlyings;
            view.pairs = selector.stats.pairs;
            view.eligible_strikes = selector.stats.eligible_strikes;
            view.excluded_strikes = selector.stats.excluded_strikes;
        });
    }

    pub(crate) fn margin_sweep_measured(&self, micros: u64) {
        self.update(move |snapshot, _| snapshot.latency.record_margin_sweep(micros));
    }

    pub(crate) fn feed_subscribed(&self, instruments: usize, messages: usize, largest: usize) {
        self.update(move |snapshot, _| {
            snapshot.feed.subscribed = instruments;
            snapshot.feed.market_data.messages_sent = messages;
            snapshot
                .limits
                .set_universe(instruments as u64, largest as u64);
        });
    }

    pub(crate) fn feed_generation(&self, generation: u32, coverage: Coverage, origin_ms: i64) {
        self.update(move |snapshot, _| {
            snapshot.feed.market_data = MarketDataView {
                generation,
                ..MarketDataView::default()
            };
            snapshot.feed.market_data.absorb(coverage, origin_ms);
            snapshot.feed.subscribed = 0;
            snapshot.limits.clear_universe();
        });
    }

    pub(crate) fn record_consent(&self) {
        self.update(|snapshot, now| snapshot.limits.record_consent(now / 1_000));
    }

    pub(crate) fn record_rest_call(&self) {
        self.update(|snapshot, now| snapshot.limits.record_rest_call(now / 1_000));
    }

    pub(crate) fn record_quote_call(&self) {
        self.update(|snapshot, now| snapshot.limits.record_quote_call(now / 1_000));
    }

    pub(crate) fn set_option_universe(
        &self,
        legs: usize,
        total: usize,
        messages: usize,
        strikes_per_side: usize,
    ) {
        self.update(move |snapshot, _| {
            if let Some(catalog) = snapshot.catalog.as_mut() {
                catalog.strikes_per_side = strikes_per_side;
                catalog.band_subscribed = legs;
                catalog.planned_total = total;
                catalog.planned_messages = messages;
                catalog.planned_connections = total.div_ceil(MAX_PER_CONNECTION);
                catalog.planned_spare = MAX_PER_CONNECTION.saturating_sub(total);
            }
        });
    }

    pub(crate) fn consents_used(&self) -> u64 {
        self.sender.borrow().limits.consents()
    }

    pub(crate) fn postback(&self, outcome: PostbackOutcome, bytes: usize) {
        self.update(move |snapshot, now| {
            match outcome {
                PostbackOutcome::Stored => snapshot.feed.postbacks_stored += 1,
                PostbackOutcome::Oversized => snapshot.feed.postbacks_rejected += 1,
                PostbackOutcome::Unwritable => snapshot.feed.postbacks_failed += 1,
            }
            let kind = match outcome {
                PostbackOutcome::Stored => EventKind::Postback,
                _ => EventKind::Problem,
            };
            snapshot.record(
                kind,
                format!("postback {}, {bytes} bytes", outcome.label()),
                now,
            );
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/telemetry.rs"]
mod tests;
