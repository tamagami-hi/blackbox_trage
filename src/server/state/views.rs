use serde::Serialize;

use crate::box_arbitrage::universe::Catalog;
use crate::dhan::instruments::{MAX_CONNECTIONS, MAX_PER_CONNECTION};
use crate::market::session::MarketState;
use crate::market_data::{Coverage, Staleness};
use crate::storage::activity::Severity;
use crate::storage::db::Health;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    Starting,
    Authenticating,
    AuthFailed,
    LoadingInstruments,
    InstrumentsFailed,
    Ready,
    FeedConnected,
    FeedDisconnected,
    Reset,
    Halted,
}

impl Phase {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Authenticating => "authenticating",
            Self::AuthFailed => "auth failed",
            Self::LoadingInstruments => "loading instruments",
            Self::InstrumentsFailed => "instruments failed",
            Self::Ready => "ready",
            Self::FeedConnected => "feed connected",
            Self::FeedDisconnected => "feed disconnected",
            Self::Reset => "reset",
            Self::Halted => "halted",
        }
    }

    pub(crate) const fn is_healthy(self) -> bool {
        matches!(self, Self::Ready | Self::FeedConnected)
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CatalogView {
    pub(crate) spot_instruments: usize,
    pub(crate) spot_messages: usize,
    pub(crate) index_underlyings: usize,
    pub(crate) stock_underlyings: usize,
    pub(crate) spot_index: usize,
    pub(crate) spot_equity: usize,
    pub(crate) dropped: Vec<String>,
    pub(crate) band_ladders: usize,
    pub(crate) band_legs: usize,
    pub(crate) band_subscribed: usize,
    pub(crate) planned_total: usize,
    pub(crate) planned_messages: usize,
    pub(crate) planned_connections: usize,
    pub(crate) planned_spare: usize,
    pub(crate) per_connection: usize,
    pub(crate) max_connections: usize,
}

impl CatalogView {
    pub(super) fn from_catalog(catalog: &Catalog) -> Self {
        let report = &catalog.report;

        Self {
            spot_instruments: catalog.spot.len(),
            spot_messages: catalog.spot.message_count(),
            index_underlyings: report.index_underlyings,
            stock_underlyings: report.stock_underlyings,
            spot_index: report.spot_index,
            spot_equity: report.spot_equity,
            dropped: report
                .unresolved
                .iter()
                .map(|key| format!("{} {}", key.segment.as_str(), key.symbol))
                .collect(),
            band_ladders: report.band_chains,
            band_legs: report.band_legs,
            band_subscribed: 0,
            planned_total: 0,
            planned_messages: 0,
            planned_connections: 0,
            planned_spare: 0,
            per_connection: MAX_PER_CONNECTION,
            max_connections: MAX_CONNECTIONS,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct StalenessView {
    #[serde(skip_serializing)]
    pub(crate) oldest_at_ms: Option<i64>,
    pub(crate) age_ms: Option<u64>,
    pub(crate) missing: usize,
    pub(crate) tracked: usize,
}

impl StalenessView {
    fn from_staleness(staleness: Staleness, origin_ms: i64) -> Self {
        Self {
            oldest_at_ms: staleness
                .oldest_at_us
                .map(|at| origin_ms + (at / 1_000) as i64),
            age_ms: None,
            missing: staleness.missing,
            tracked: staleness.tracked,
        }
    }

    fn age(&mut self, now_ms: i64) {
        self.age_ms = self
            .oldest_at_ms
            .map(|at| now_ms.saturating_sub(at).max(0) as u64);
    }
}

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
    pub(crate) duplicate_refuted: usize,
    pub(crate) exits_held: usize,
    pub(crate) exits_refuted: usize,
    pub(crate) depth_thinned: usize,
    pub(crate) depth_pad_percent: u32,
    pub(crate) minimum_hold_ms: i64,
    pub(crate) exits_waiting_hold: usize,
    pub(crate) exits_deferred_by_hold: usize,
    pub(crate) commands_dropped: u64,
    pub(crate) past_close_by: bool,
    pub(crate) held_overnight: usize,
    pub(crate) expiring_open: usize,
    pub(crate) entries_after_close_by: u64,
    pub(crate) revision: Option<u64>,
    pub(crate) budget_since_ms: Option<i64>,
    pub(crate) budget_realised_gains: Option<String>,
    pub(crate) budget_realised_losses: Option<String>,
    pub(crate) proposals_detail: Vec<ProposalView>,
    pub(crate) exits_detail: Vec<ExitSignalView>,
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

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct MarketDataView {
    pub(crate) generation: u32,
    pub(crate) messages_sent: usize,
    pub(crate) spots_live: usize,
    pub(crate) contracts_live: usize,
    pub(crate) depth_live: usize,
    pub(crate) updated_last_second: usize,
    pub(crate) updates_last_second: usize,
    pub(crate) updates_this_tick: usize,
    pub(crate) sweep_seen: usize,
    pub(crate) sweeps_completed: u64,
    pub(crate) activity: StalenessView,
    pub(crate) books: StalenessView,
    pub(crate) spot_quotes: StalenessView,
    pub(crate) packets: u64,
    pub(crate) unsupported: u64,
    pub(crate) unrouted: u64,
    pub(crate) malformed: u64,
    pub(crate) length_mismatch: u64,
    pub(crate) depth_unordered: u64,
    pub(crate) negative_quantity: u64,
}

impl MarketDataView {
    pub(super) fn absorb(&mut self, coverage: Coverage, origin_ms: i64) {
        self.spots_live = coverage.spots_live;
        self.contracts_live = coverage.contracts_live;
        self.depth_live = coverage.depth_live;
        self.updated_last_second = coverage.updated_last_second;
        self.updates_last_second = coverage.updates_last_second;
        self.updates_this_tick = coverage.updates_this_tick;
        self.sweep_seen = coverage.sweep_seen;
        self.sweeps_completed = coverage.sweeps_completed;
        self.activity = StalenessView::from_staleness(coverage.activity, origin_ms);
        self.books = StalenessView::from_staleness(coverage.books, origin_ms);
        self.spot_quotes = StalenessView::from_staleness(coverage.spot_quotes, origin_ms);
        self.packets = coverage.packets;
        self.unsupported = coverage.unsupported;
        self.unrouted = coverage.unrouted;
        self.malformed = coverage.malformed;
        self.length_mismatch = coverage.length_mismatch;
        self.depth_unordered = coverage.depth_unordered;
        self.negative_quantity = coverage.negative_quantity;
    }

    pub(super) fn age(&mut self, now_ms: i64) {
        self.activity.age(now_ms);
        self.books.age(now_ms);
        self.spot_quotes.age(now_ms);
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct FeedView {
    pub(crate) connected: bool,
    pub(crate) connects: u64,
    pub(crate) disconnects: u64,
    pub(crate) frames: u64,
    pub(crate) bytes: u64,
    pub(crate) last_frame_at_ms: Option<i64>,
    pub(crate) subscribed: usize,
    pub(crate) market_data: MarketDataView,
    pub(crate) postbacks_stored: u64,
    pub(crate) postbacks_rejected: u64,
    pub(crate) postbacks_failed: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct LoginView {
    pub(crate) pending: bool,
    pub(crate) totp_configured: bool,
    pub(crate) browser_configured: bool,
    pub(crate) window: &'static str,
    pub(crate) waiting_for_window: Option<String>,
    pub(crate) consent_url: Option<String>,
    pub(crate) requested_at_ms: Option<i64>,
    pub(crate) completed_at_ms: Option<i64>,
    pub(crate) attempts: u64,
    pub(crate) failures: u64,
    pub(crate) last_error: Option<String>,
    pub(crate) cached_session: Option<CachedSession>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CachedSession {
    pub(crate) obtained_today: bool,
    pub(crate) valid_for: String,
    pub(crate) expires_at_ms: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EventKind {
    Phase,
    Login,
    Feed,
    Catalog,
    Postback,
    Execution,
    Problem,
}

impl EventKind {
    pub(crate) const fn source(self) -> &'static str {
        match self {
            Self::Phase => "phase",
            Self::Login => "login",
            Self::Feed => "feed",
            Self::Catalog => "catalog",
            Self::Postback => "postback",
            Self::Execution => "execution",
            Self::Problem => "problem",
        }
    }

    pub(super) const fn severity(self) -> Severity {
        match self {
            Self::Problem => Severity::Error,
            Self::Catalog => Severity::Success,
            _ => Severity::Info,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Event {
    pub(crate) at_ms: i64,
    pub(crate) kind: EventKind,
    pub(crate) severity: Severity,
    pub(crate) text: String,
}

pub(crate) const MAX_EVENTS: usize = 200;

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct StorageView {
    pub(crate) activity_journal: bool,
    pub(crate) database: Health,
    pub(crate) database_label: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct MarketView {
    pub(crate) state: MarketState,
    pub(crate) state_label: &'static str,
    pub(crate) tradeable: bool,
    pub(crate) login_window: &'static str,
    pub(crate) market_session: &'static str,
    pub(crate) feed_closes_at: &'static str,
    pub(crate) until_feed_close: String,
    pub(crate) feed_window_open: bool,
    pub(crate) resets_at: &'static str,
    pub(crate) next_trading_day: String,
    pub(crate) until_next_session: String,
    pub(crate) holidays_configured: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PostbackOutcome {
    Stored,
    Oversized,
    Unwritable,
}

impl PostbackOutcome {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Stored => "stored",
            Self::Oversized => "rejected as oversized",
            Self::Unwritable => "could not be written",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LoginDrive {
    Scheduled,
    Manual,
    Automated,
    Cached,
}

impl LoginDrive {
    pub(super) const fn code(self) -> u8 {
        match self {
            Self::Scheduled => 1,
            Self::Manual => 2,
            Self::Automated => 3,
            Self::Cached => 4,
        }
    }

    pub(super) const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Scheduled),
            2 => Some(Self::Manual),
            3 => Some(Self::Automated),
            4 => Some(Self::Cached),
            _ => None,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Manual => "manual",
            Self::Automated => "automated",
            Self::Cached => "cached",
        }
    }
}
