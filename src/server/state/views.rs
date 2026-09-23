use serde::Serialize;

use crate::dhan_api::instruments::{Catalog, MAX_CONNECTIONS, MAX_PER_CONNECTION};
use crate::market::session::MarketState;
use crate::market_data::{Coverage, Staleness};
use crate::storage::activity::Severity;
use crate::storage::db::Health;
use crate::strategy::fees::{RateCard, Tariffs};
use crate::strategy::money::{Money, format_rupees};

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
pub(crate) struct ProfilesView {
    pub(crate) names: Vec<String>,
    pub(crate) active_name: Option<String>,
    pub(crate) active_revision: Option<u64>,
    pub(crate) saved_revision: Option<u64>,
    pub(crate) applied_at_ms: Option<i64>,
    /// The statutory charges the active revision prices with. `None` when no
    /// revision is active, because there is then no card in force and showing
    /// the compiled defaults would claim otherwise.
    pub(crate) tariffs: Option<TariffsView>,
}

impl ProfilesView {
    /// Built in one place so the boot path and the save path cannot drift.
    pub(crate) fn of(profiles: &crate::control::revisions::Profiles) -> Self {
        Self {
            names: profiles.names(),
            active_name: profiles.active_name.clone(),
            active_revision: profiles.active.map(|active| active.revision),
            saved_revision: profiles
                .active_name
                .as_ref()
                .and_then(|name| profiles.saved_revision(name)),
            applied_at_ms: profiles.active.map(|active| active.applied_at_ms),
            tariffs: profiles
                .active_profile()
                .map(|profile| TariffsView::of(&profile.tariffs)),
        }
    }
}

/// One statutory charge, carried twice on purpose.
///
/// `micro_percent` is the stored integer an editor must round-trip without loss.
/// `percent` is the same number formatted the way the source document prints it,
/// so an operator comparing the console against an NSE page is comparing like
/// with like instead of decoding a scaled integer.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct TariffRowView {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) micro_percent: i64,
    pub(crate) percent: String,
    pub(crate) basis: &'static str,
    pub(crate) source: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TariffsView {
    pub(crate) version: String,
    pub(crate) brokerage_per_order: String,
    pub(crate) brokerage_per_order_paise: i64,
    pub(crate) rows: Vec<TariffRowView>,
    /// Whether these rates have been reconciled against a real contract note.
    /// Published rates are a strong source and still not a priced fill; the
    /// console says which it is rather than letting the reader assume.
    pub(crate) contract_note_verified: bool,
}

impl TariffsView {
    pub(crate) fn of(tariffs: &Tariffs) -> Self {
        Self {
            version: RateCard::of(tariffs).version.label(),
            brokerage_per_order: format_rupees(Money::from_paise(
                tariffs.brokerage_per_order_paise,
            )),
            brokerage_per_order_paise: tariffs.brokerage_per_order_paise,
            rows: vec![
                row(
                    "sell_securities_transaction_tax",
                    "securities transaction tax",
                    tariffs.sell_securities_transaction_tax,
                    "premium turnover, sell legs only",
                    "NSE / Finance Act 2026, effective 2026-04-01",
                ),
                row(
                    "exchange_transaction",
                    "exchange transaction charge",
                    tariffs.exchange_transaction,
                    "premium turnover, both sides",
                    "NSE",
                ),
                row(
                    "investor_protection_fund",
                    "investor protection fund",
                    tariffs.investor_protection_fund,
                    "premium turnover, both sides",
                    "NSE",
                ),
                row(
                    "securities_board",
                    "SEBI turnover fee",
                    tariffs.securities_board,
                    "premium turnover, both sides",
                    "SEBI",
                ),
                row(
                    "buy_stamp_duty",
                    "stamp duty",
                    tariffs.buy_stamp_duty,
                    "premium turnover, buy legs only",
                    "state stamp duty, buy side",
                ),
                row(
                    "goods_and_services_tax",
                    "GST",
                    tariffs.goods_and_services_tax,
                    "brokerage + exchange + SEBI, not on STT or stamp duty",
                    "GST Council",
                ),
            ],
            contract_note_verified: false,
        }
    }
}

fn row(
    key: &'static str,
    label: &'static str,
    micro_percent: i64,
    basis: &'static str,
    source: &'static str,
) -> TariffRowView {
    TariffRowView {
        key,
        label,
        micro_percent,
        percent: format_micro_percent(micro_percent),
        basis,
        source,
    }
}

/// Renders micro-percent the way the source documents print it: 150000 reads as
/// `0.15%`, 35030 as `0.03503%`, 18000000 as `18%`. Trailing zeroes are dropped
/// so a rate is not made to look more precise than it is.
pub(crate) fn format_micro_percent(micro_percent: i64) -> String {
    let whole = micro_percent / 1_000_000;
    let fraction = (micro_percent % 1_000_000).unsigned_abs();
    if fraction == 0 {
        return format!("{whole}");
    }
    let mut digits = format!("{fraction:06}");
    while digits.ends_with('0') {
        digits.pop();
    }
    format!("{whole}.{digits}")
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
    pub(crate) margin_known: usize,
    pub(crate) margin_unknown_cached: usize,
    pub(crate) margin_hints: usize,
    pub(crate) committed_reservations: usize,
    pub(crate) base_budget: String,
    pub(crate) effective_budget: String,
    pub(crate) authoritative_budget: Option<String>,
    pub(crate) committed_margin: Option<String>,
    pub(crate) reserved_this_pass: String,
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
