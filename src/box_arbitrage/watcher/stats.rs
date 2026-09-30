use super::evaluator::{AdmissionCounts, ArmCounts, DuplicationCounts};
use super::monitor::MonitorCounts;
use crate::box_arbitrage::margin::budget::Ledger;
use crate::box_arbitrage::margin::table::Coverage;
use crate::common::money::Money;
use crate::control::RunState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WatcherStats {
    pub(crate) evaluations: u64,
    pub(crate) coalesced: u64,
    pub(crate) heartbeats: u64,
    pub(crate) skipped_unconfigured: u64,
    pub(crate) skipped_stopped: u64,
    pub(crate) entries_drained: u64,
    pub(crate) run_state: RunState,
    pub(crate) heartbeat_ms: u64,
    pub(crate) last_scan_us: u64,
    pub(crate) evaluation_us: Option<u64>,
    pub(crate) newest_update_age_us: Option<u64>,
    pub(crate) proposals: usize,
    pub(crate) touch: ArmCounts,
    pub(crate) depth: ArmCounts,
    pub(crate) monitor: MonitorCounts,
    pub(crate) admission: AdmissionCounts,
    pub(crate) duplication: DuplicationCounts,
    pub(crate) margin: Coverage,
    pub(crate) committed_reservations: usize,
    pub(crate) reserved_this_pass: Money,
    pub(crate) in_flight_entries: usize,
    pub(crate) in_flight_exits: usize,
    pub(crate) in_flight_unwinds: usize,
    pub(crate) in_flight_margin: Option<Money>,
    pub(crate) exits_held: usize,
    pub(crate) exits_refuted: usize,
    pub(crate) exits_waiting_hold: usize,
    pub(crate) exits_deferred_by_hold: usize,
    pub(crate) minimum_hold_ms: i64,
    pub(crate) depth_pad_percent: u32,
    pub(crate) commands_dropped: u64,
    pub(crate) past_close_by: bool,
    pub(crate) past_entries_stop: bool,
    pub(crate) held_overnight: usize,
    pub(crate) expiring_open: usize,
    pub(crate) entries_after_entry_stop: u64,
    pub(crate) live_needs_depth: bool,
    pub(crate) entries_live_on_touch: u64,
    pub(crate) budget_since_ms: Option<i64>,
    pub(crate) budget_realised: Option<Ledger>,
    pub(crate) revision: Option<u64>,
}
