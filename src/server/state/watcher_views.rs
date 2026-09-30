use serde::Serialize;

use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::watcher::monitor::{BoxMark, Mark};
use crate::common::money::{Money, format_rupees};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProposalView {
    pub(crate) box_id: String,
    pub(crate) direction: &'static str,
    pub(crate) quantity: u32,
    pub(crate) gross_edge: String,
    pub(crate) expected_net: String,
    pub(crate) entry_charges: String,
    pub(crate) exit_charge_estimate: String,
    pub(crate) levels_used: Vec<usize>,
    pub(crate) contract_ids: Vec<i32>,
    pub(crate) margin_required: String,
    pub(crate) rate_card_version: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExitSignalView {
    pub(crate) intent: String,
    pub(crate) reason: &'static str,
    pub(crate) net_pnl: String,
    pub(crate) realisable_net: String,
    pub(crate) remaining_edge: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BoxMarkView {
    pub(crate) intent: String,
    pub(crate) mode: &'static str,
    pub(crate) opened_at_ms: i64,
    pub(crate) held_ms: i64,
    pub(crate) book_age_ms: Option<u64>,
    pub(crate) book: &'static str,
    pub(crate) net_pnl: Option<String>,
    pub(crate) realisable_net: Option<String>,
    pub(crate) remaining_edge: Option<String>,
    pub(crate) closing_credit: Option<String>,
    pub(crate) exit_charge_estimate: Option<String>,
    pub(crate) profit_target: Option<String>,
    pub(crate) gap_to_target: Option<String>,
    pub(crate) convergence_threshold: Option<String>,
    pub(crate) minimum_exit_net: Option<String>,
    pub(crate) unpriced_reason: Option<&'static str>,
}

impl BoxMarkView {
    fn of(mark: &BoxMark, now_ms: i64) -> Self {
        let common = Self {
            intent: mark.intent.to_string(),
            mode: mark.mode.label(),
            opened_at_ms: mark.opened_at_ms,
            held_ms: now_ms.saturating_sub(mark.opened_at_ms).max(0),
            book_age_ms: mark.book_age_us.map(|age| age / 1_000),
            book: mark.book.label(),
            net_pnl: None,
            realisable_net: None,
            remaining_edge: None,
            closing_credit: None,
            exit_charge_estimate: None,
            profit_target: None,
            gap_to_target: None,
            convergence_threshold: None,
            minimum_exit_net: None,
            unpriced_reason: None,
        };
        match mark.mark {
            Mark::Unpriced(reason) => Self {
                unpriced_reason: Some(reason),
                ..common
            },
            Mark::Priced(priced) => Self {
                net_pnl: Some(format_rupees(priced.net_pnl)),
                realisable_net: Some(format_rupees(priced.realisable_net)),
                remaining_edge: Some(format_rupees(priced.remaining_edge)),
                closing_credit: Some(format_rupees(priced.closing_credit)),
                exit_charge_estimate: Some(format_rupees(priced.exit_charge_estimate)),
                profit_target: Some(format_rupees(priced.profit_target)),
                gap_to_target: priced
                    .profit_target
                    .sub(priced.floor_net)
                    .map(format_rupees),
                convergence_threshold: Some(format_rupees(priced.convergence_threshold)),
                minimum_exit_net: Some(format_rupees(priced.minimum_exit_net)),
                ..common
            },
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct UnrealisedView {
    pub(crate) paper: Option<String>,
    pub(crate) live: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct MarksView {
    pub(crate) priced: usize,
    pub(crate) unpriced: usize,
    pub(crate) unrealised: UnrealisedView,
    pub(crate) rows: Vec<BoxMarkView>,
}

fn unrealised_of(marks: &[BoxMark], mode: Mode) -> Option<String> {
    marks
        .iter()
        .filter(|mark| mark.mode == mode)
        .try_fold(Money::ZERO, |total, mark| match mark.mark {
            Mark::Priced(priced) => total.add(priced.net_pnl),
            Mark::Unpriced(_) => None,
        })
        .map(format_rupees)
}

impl MarksView {
    pub(crate) fn of(marks: &[BoxMark], now_ms: i64) -> Self {
        Self {
            priced: marks
                .iter()
                .filter(|mark| matches!(mark.mark, Mark::Priced(_)))
                .count(),
            unpriced: marks
                .iter()
                .filter(|mark| matches!(mark.mark, Mark::Unpriced(_)))
                .count(),
            unrealised: UnrealisedView {
                paper: unrealised_of(marks, Mode::Paper),
                live: unrealised_of(marks, Mode::Live),
            },
            rows: marks
                .iter()
                .map(|mark| BoxMarkView::of(mark, now_ms))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct WatcherView {
    pub(crate) configured: bool,
    pub(crate) unconfigured_reason: Option<String>,
    pub(crate) authorising_arm: &'static str,
    pub(crate) heartbeat_ms: u64,
    pub(crate) evaluations: u64,
    pub(crate) coalesced: u64,
    pub(crate) heartbeats: u64,
    pub(crate) last_sequence: u64,
    pub(crate) last_scan_us: u64,
    pub(crate) newest_update_age_us: Option<u64>,
    pub(crate) proposals: usize,
    pub(crate) touch_evaluated: usize,
    pub(crate) touch_qualified: usize,
    pub(crate) touch_unpriced: usize,
    pub(crate) touch_best_net: Option<String>,
    pub(crate) depth_evaluated: usize,
    pub(crate) depth_qualified: usize,
    pub(crate) depth_unpriced: usize,
    pub(crate) depth_best_net: Option<String>,
    pub(crate) open_boxes: usize,
    pub(crate) exit_signals: usize,
    pub(crate) generation: u32,
    pub(crate) admitted: usize,
    pub(crate) margin_unknown: usize,
    pub(crate) margin_pending: usize,
    pub(crate) insufficient_headroom: usize,
    pub(crate) exact_above_headroom: usize,
    pub(crate) entries_stopped: bool,
    pub(crate) entries_stopped_reason: Option<&'static str>,
    pub(crate) skipped_stopped: u64,
    pub(crate) entries_drained: u64,
    pub(crate) run_state: &'static str,
    pub(crate) run_state_detail: Option<&'static str>,
    pub(crate) margin_keys: usize,
    pub(crate) margin_measured: usize,
    pub(crate) margin_stale: usize,
    pub(crate) margin_failed: usize,
    pub(crate) margin_unmeasured: usize,
    pub(crate) margin_oldest_ms: Option<i64>,
    pub(crate) margin_last_failure: Option<String>,
    pub(crate) committed_reservations: usize,
    pub(crate) base_budget: String,
    pub(crate) effective_budget: String,
    pub(crate) authoritative_budget: Option<String>,
    pub(crate) committed_margin: Option<String>,
    pub(crate) reserved_this_pass: String,
    pub(crate) in_flight_entries: usize,
    pub(crate) in_flight_exits: usize,
    pub(crate) in_flight_unwinds: usize,
    pub(crate) in_flight_margin: Option<String>,
    pub(crate) duplicate_in_flight: usize,
    pub(crate) duplicate_underlying_held: usize,
    pub(crate) duplicate_pair_taken: usize,
    pub(crate) duplicate_refuted: usize,
    pub(crate) exits_held: usize,
    pub(crate) exits_refuted: usize,
    pub(crate) depth_thinned: usize,
    pub(crate) deep_passed: usize,
    pub(crate) deep_awaiting: usize,
    pub(crate) deep_short: usize,
    pub(crate) depth_pad_percent: u32,
    pub(crate) minimum_hold_ms: i64,
    pub(crate) exits_waiting_hold: usize,
    pub(crate) exits_deferred_by_hold: usize,
    pub(crate) commands_dropped: u64,
    pub(crate) past_close_by: bool,
    pub(crate) past_entries_stop: bool,
    pub(crate) held_overnight: usize,
    pub(crate) expiring_open: usize,
    pub(crate) entries_after_entry_stop: u64,
    pub(crate) revision: Option<u64>,
    pub(crate) budget_since_ms: Option<i64>,
    pub(crate) budget_realised_gains: Option<String>,
    pub(crate) budget_realised_losses: Option<String>,
    pub(crate) proposals_detail: Vec<ProposalView>,
    pub(crate) exits_detail: Vec<ExitSignalView>,
    pub(crate) marks: MarksView,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct EvaluationView {
    pub(crate) captures: u64,
    pub(crate) deferred_captures: u64,
    pub(crate) full_copies: u64,
    pub(crate) buffer_allocations: u64,
    pub(crate) buffer_reclamations: u64,
    pub(crate) idle_buffers: usize,
    pub(crate) sequence: u64,
    pub(crate) copied_contracts: usize,
    pub(crate) tracked_contracts: usize,
    pub(crate) capture_us: u64,
    pub(crate) newest_update_age_us: Option<u64>,
    pub(crate) frame_interval_p50_us: Option<u64>,
    pub(crate) band: &'static str,
    pub(crate) selector_rebuilds: u64,
    pub(crate) recentres: u64,
    pub(crate) eligible_underlyings: usize,
    pub(crate) incomplete_windows: usize,
    pub(crate) unpriced_underlyings: usize,
    pub(crate) pairs: usize,
    pub(crate) eligible_strikes: usize,
    pub(crate) excluded_strikes: usize,
}

#[cfg(test)]
#[path = "../../../tests/server/state/watcher_views.rs"]
mod tests;
