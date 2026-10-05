use super::orders::ResidualBox;
use super::records::Mode;
use super::recovery::HeldBox;
use super::tally::ModeTallies;
use crate::box_arbitrage::margin::budget::Ledger;
use crate::common::money::Money;
use crate::metrics::latency::LegStage;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ExecutionStats {
    pub(crate) mode: Mode,
    pub(crate) by_mode: ModeTallies,
    pub(crate) entries_accepted: u64,
    pub(crate) entries_established: u64,
    pub(crate) entries_aborted: u64,
    pub(crate) entries_missed: u64,
    pub(crate) fastest_round_trip_ms: Option<i64>,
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
    pub(crate) unwinds_requested: u64,
    pub(crate) unwinds_accepted: u64,
    pub(crate) unwinds_flattened: u64,
    pub(crate) unwinds_refused_unknown: u64,
    pub(crate) commands_refused_stopped: u64,
    pub(crate) entries_refused_draining: u64,
    pub(crate) journal_records: u64,
    pub(crate) failures: u64,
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
    pub(crate) realised: Ledger,
    pub(crate) committed: Option<Money>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ExecutionReport {
    pub(crate) stats: ExecutionStats,
    pub(crate) residual: Vec<ResidualBox>,
    pub(crate) open: Vec<HeldBox>,
    pub(crate) unresolved: Vec<HeldBox>,
    pub(crate) exit_requested: Vec<String>,
    pub(crate) timings: Vec<(LegStage, u64)>,
    pub(crate) backend: Vec<u64>,
    pub(crate) established: Vec<u64>,
    pub(crate) faults: Vec<String>,
    pub(crate) orders_sent_seconds: Vec<i64>,
}
