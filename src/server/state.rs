use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::Serialize;
use tokio::sync::{Notify, watch};

use crate::control::profiles::Profile;
use crate::control::revisions::{self, Profiles, Refused};
use crate::control::{self, Environment, Settings, Switch, SwitchView};
use crate::dhan_api::instruments::{Catalog, MAX_CONNECTIONS, MAX_PER_CONNECTION};
use crate::margin::admission::Blocked;
use crate::margin::budget::Budget;
use crate::market::calendar::Holidays;
use crate::market::session::{self, MarketState};
use crate::market::{calendar, clock};
use crate::market_data::snapshot::PublishStats;
use crate::market_data::{Coverage, Staleness};
use crate::metrics::MetricsView;
use crate::metrics::latency::Latency;
use crate::metrics::limits::Limits;
use crate::pipeline::{Pipeline, Stage, Status};
use crate::storage::activity::{self, Severity};
use crate::storage::db::Health;
use crate::storage::{Database, Journal};
use crate::strategy::depth::SideSummary;
use crate::strategy::money::{Money, format_rupees};
use crate::strategy::selector::SelectorSummary;
use crate::watcher::evaluator::Evaluation;
use crate::watcher::scheduler::WatcherStats;
use crate::watcher::summaries::Arm;

pub(crate) const PUBLISHED_PROPOSALS: usize = 8;
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) const PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

pub(crate) const FEED_SILENCE_LIMIT_MS: u64 = 40_000;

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
    fn from_catalog(catalog: &Catalog) -> Self {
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
    pub(crate) rate_card_version: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExitSignalView {
    pub(crate) box_id: String,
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
    pub(crate) margin_known: usize,
    pub(crate) margin_unknown_cached: usize,
    pub(crate) margin_hints: usize,
    pub(crate) committed_reservations: usize,
    pub(crate) base_budget: String,
    pub(crate) effective_budget: String,
    pub(crate) authoritative_budget: Option<String>,
    pub(crate) committed_margin: String,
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
    fn absorb(&mut self, coverage: Coverage, origin_ms: i64) {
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

    fn age(&mut self, now_ms: i64) {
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
            Self::Problem => "problem",
        }
    }

    const fn severity(self) -> Severity {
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

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Snapshot {
    pub(crate) version: &'static str,
    pub(crate) profile: &'static str,
    pub(crate) sequence: u64,
    pub(crate) phase: Phase,
    pub(crate) phase_label: &'static str,
    pub(crate) detail: String,
    pub(crate) started_at_ms: i64,
    pub(crate) updated_at_ms: i64,
    pub(crate) uptime_seconds: i64,
    pub(crate) as_of: Option<String>,
    pub(crate) catalog: Option<CatalogView>,
    pub(crate) feed: FeedView,
    pub(crate) evaluation: EvaluationView,
    pub(crate) watcher: WatcherView,
    pub(crate) profiles_view: ProfilesView,
    pub(crate) login: LoginView,
    pub(crate) market: Option<MarketView>,
    pub(crate) metrics: Option<MetricsView>,
    pub(crate) switches: Vec<SwitchView>,
    pub(crate) storage: StorageView,
    #[serde(skip)]
    pub(crate) settings: Settings,
    #[serde(skip)]
    pub(crate) profiles: Profiles,
    #[serde(skip)]
    pub(crate) latency: Latency,
    #[serde(skip)]
    pub(crate) limits: Limits,
    pub(crate) pipeline: Pipeline,
    pub(crate) events: VecDeque<Event>,
    #[serde(skip)]
    pub(crate) events_recorded: u64,
}

impl Snapshot {
    fn new(now: i64) -> Self {
        Self {
            version: VERSION,
            profile: PROFILE,
            sequence: 0,
            phase: Phase::Starting,
            phase_label: Phase::Starting.label(),
            detail: String::new(),
            started_at_ms: now,
            updated_at_ms: now,
            uptime_seconds: 0,
            as_of: None,
            catalog: None,
            feed: FeedView::default(),
            evaluation: EvaluationView::default(),
            watcher: WatcherView::default(),
            profiles_view: ProfilesView::default(),
            market: None,
            metrics: None,
            switches: Vec::new(),
            storage: StorageView {
                activity_journal: false,
                database: Health::Disabled,
                database_label: Health::Disabled.label(),
            },
            settings: Settings::default(),
            profiles: Profiles::default(),
            latency: Latency::default(),
            limits: Limits::default(),
            pipeline: Pipeline::new(),
            login: LoginView {
                totp_configured: crate::dhan_api::dhan_oauth::totp::is_configured(),
                browser_configured: crate::dhan_api::dhan_oauth::browser_configured(),
                window: crate::market::session::LOGIN_LABEL,
                ..LoginView::default()
            },
            events: VecDeque::new(),
            events_recorded: 0,
        }
    }

    fn record(&mut self, kind: EventKind, text: impl Into<String>, now: i64) {
        self.record_as(kind, kind.severity(), text, now);
    }

    fn record_as(
        &mut self,
        kind: EventKind,
        severity: Severity,
        text: impl Into<String>,
        now: i64,
    ) {
        self.events.push_back(Event {
            at_ms: now,
            kind,
            severity,
            text: text.into(),
        });
        self.events_recorded += 1;
        while self.events.len() > MAX_EVENTS {
            self.events.pop_front();
        }
    }

    pub(crate) fn derive(&mut self, now_ms: i64, holidays: &Holidays) {
        self.uptime_seconds = (now_ms - self.started_at_ms) / 1_000;
        let now = now_ms / 1_000;
        let state = session::state_at(now, holidays);
        self.market = Some(MarketView {
            state,
            state_label: state.label(),
            tradeable: state.is_tradeable(),
            login_window: session::LOGIN_LABEL,
            market_session: session::MARKET_LABEL,
            feed_closes_at: session::FEED_CLOSE_LABEL,
            until_feed_close: clock::describe(session::seconds_until_feed_close(now)),
            feed_window_open: session::feed_window_open(now),
            resets_at: session::RESET_LABEL,
            next_trading_day: session::next_trading_day_iso(now, holidays),
            until_next_session: clock::describe(session::seconds_until_next_market_open(
                now, holidays,
            )),
            holidays_configured: holidays.len(),
        });
        self.metrics = Some(MetricsView {
            latency: self.latency.view(),
            limits: self.limits.view(now),
        });
        self.feed.market_data.age(now_ms);
        self.switches = control::view(&self.settings, &environment(state));
    }

    pub(crate) fn set_storage(&mut self, attached: bool, database: Health) {
        self.storage = StorageView {
            activity_journal: attached,
            database,
            database_label: database.label(),
        };
    }

    pub(crate) fn feed_age_ms(&self, now: i64) -> Option<u64> {
        self.feed
            .last_frame_at_ms
            .map(|at| now.saturating_sub(at).max(0) as u64)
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
    const fn code(self) -> u8 {
        match self {
            Self::Scheduled => 1,
            Self::Manual => 2,
            Self::Automated => 3,
            Self::Cached => 4,
        }
    }

    const fn from_code(code: u8) -> Option<Self> {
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

#[derive(Clone)]
pub(crate) struct EngineState {
    sender: Arc<watch::Sender<Snapshot>>,
    login_request: Arc<AtomicU8>,
    login_signal: Arc<Notify>,
    control_signal: Arc<Notify>,
    holidays: Arc<Holidays>,
    journal: Arc<Journal>,
    database: Arc<Database>,
}

fn environment(market: MarketState) -> Environment {
    Environment {
        browser_configured: crate::dhan_api::dhan_oauth::browser_configured(),
        telegram_configured: crate::telegram::Channel::is_configured(),
        execution_built: false,
        market,
    }
}

impl EngineState {
    pub(crate) fn new() -> Self {
        let holidays = calendar::load(&calendar::path());
        println!(
            "Market calendar: {} holiday(s) configured, weekends always closed",
            holidays.len()
        );
        let settings = control::load(&control::path());
        crate::telegram::set_outbound_enabled(settings.telegram_updates);
        if settings.kill_switch {
            println!("Kill switch is ENGAGED from the last run; the engine will not cycle.");
        }
        let profiles = revisions::load(&revisions::path());
        let mut initial = Snapshot::new(now_millis());
        initial.profiles_view = ProfilesView {
            names: profiles.names(),
            active_name: profiles.active_name.clone(),
            active_revision: profiles.active.map(|active| active.revision),
            saved_revision: profiles
                .active_name
                .as_ref()
                .and_then(|name| profiles.saved_revision(name)),
            applied_at_ms: profiles.active.map(|active| active.applied_at_ms),
        };
        initial.profiles = profiles;
        initial.settings = settings;
        let (sender, _) = watch::channel(initial);
        Self {
            sender: Arc::new(sender),
            login_request: Arc::new(AtomicU8::new(0)),
            login_signal: Arc::new(Notify::new()),
            control_signal: Arc::new(Notify::new()),
            holidays: Arc::new(holidays),
            journal: Arc::new(Journal::detached()),
            database: Arc::new(Database::from_env()),
        }
    }

    pub(crate) fn database(&self) -> &Database {
        &self.database
    }

    pub(crate) fn attach_journal(&self) {
        self.journal.attach(activity::root());
    }

    pub(crate) fn journal_sweep(&self) {
        self.journal.sweep();
    }

    pub(crate) fn switch_value(&self, switch: Switch) -> bool {
        self.sender.borrow().settings.value(switch)
    }

    pub(crate) async fn active_profile(&self) -> Option<Profile> {
        self.sender.borrow().profiles.active_profile()
    }

    pub(crate) async fn profile_save(
        &self,
        name: String,
        profile: Profile,
    ) -> Result<u64, Refused> {
        let mut profiles = self.sender.borrow().profiles.clone();
        let now_ms = now_millis();
        let revision = profiles.save(&name, profile, now_ms)?;
        self.persist_profiles(profiles).await.map(|()| revision)
    }

    pub(crate) async fn profile_apply(
        &self,
        name: String,
        revision: u64,
        expected_active: Option<u64>,
    ) -> Result<Profile, Refused> {
        let mut profiles = self.sender.borrow().profiles.clone();
        let now_ms = now_millis();
        let applied = profiles.apply(&name, revision, expected_active, now_ms)?;
        self.persist_profiles(profiles).await.map(|()| applied)
    }

    pub(crate) fn profile_catalogue(&self) -> Vec<serde_json::Value> {
        let held = self.sender.borrow();
        held.profiles
            .saved
            .iter()
            .map(|(name, history)| {
                serde_json::json!({
                    "name": name,
                    "revisions": history.iter().map(|entry| entry.revision).collect::<Vec<_>>(),
                    "latest": history.last().map(|entry| entry.revision),
                    "active": held
                        .profiles
                        .active_name
                        .as_deref()
                        .is_some_and(|active| active == name.as_str()),
                })
            })
            .collect()
    }

    pub(crate) fn profile_saved(&self, name: &str) -> Option<Profile> {
        self.sender
            .borrow()
            .profiles
            .latest(name)
            .map(|latest| latest.profile)
    }

    async fn persist_profiles(&self, profiles: Profiles) -> Result<(), Refused> {
        let stored = profiles.clone();
        let written =
            tokio::task::spawn_blocking(move || revisions::store(&revisions::path(), &stored))
                .await;
        match written {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                return Err(Refused::NotPersisted(format!("{error:#}")));
            }
            Err(error) => {
                return Err(Refused::NotPersisted(format!("{error}")));
            }
        }
        self.update(move |snapshot, _| {
            snapshot.profiles_view = ProfilesView {
                names: profiles.names(),
                active_name: profiles.active_name.clone(),
                active_revision: profiles.active.map(|active| active.revision),
                saved_revision: profiles
                    .active_name
                    .as_ref()
                    .and_then(|name| profiles.saved_revision(name)),
                applied_at_ms: profiles.active.map(|active| active.applied_at_ms),
            };
            snapshot.profiles = profiles.clone();
        });
        Ok(())
    }

    pub(crate) async fn switch_set(
        &self,
        switch: Switch,
        value: bool,
    ) -> Result<SwitchView, String> {
        let market = self.market_state();
        let environment = environment(market);
        let settings = self.sender.borrow().settings;
        let (available, reason) = control::availability(switch, &environment);
        if !available {
            return Err(reason);
        }
        if control::locked(switch, &settings, &environment) && !value {
            return Err("a live session is in progress; use the kill switch".to_owned());
        }

        let mut updated = settings;
        updated.set(switch, value);
        let persisted =
            tokio::task::spawn_blocking(move || control::save(&control::path(), &updated)).await;
        match persisted {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(format!("could not persist the setting: {error:#}")),
            Err(error) => return Err(format!("the settings write task failed: {error}")),
        }
        if switch == Switch::TelegramUpdates {
            crate::telegram::set_outbound_enabled(value);
        }

        self.update(move |snapshot, now| {
            snapshot.settings = updated;
            snapshot.record(
                EventKind::Login,
                format!(
                    "{} switched {}",
                    switch.label(),
                    if value { "on" } else { "off" }
                ),
                now,
            );
        });
        self.control_signal.notify_one();

        let view = control::view(&updated, &environment)
            .into_iter()
            .find(|entry| entry.key == switch.key())
            .ok_or_else(|| "unknown switch".to_owned())?;
        Ok(view)
    }

    pub(crate) async fn wait_for_control_change(&self) {
        self.control_signal.notified().await;
    }

    pub(crate) fn market_state(&self) -> MarketState {
        session::state_at(clock::now_seconds(), &self.holidays)
    }

    pub(crate) fn halted(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            let changed = snapshot.phase != Phase::Halted;
            snapshot.phase = Phase::Halted;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            if changed {
                snapshot.record(EventKind::Problem, format!("halted: {detail}"), now);
            }
        });
    }

    pub(crate) fn request_login(&self, drive: LoginDrive) {
        self.login_request.store(drive.code(), Ordering::SeqCst);
        self.note(
            EventKind::Login,
            match drive {
                LoginDrive::Cached => {
                    "a start from the cached access token was requested".to_owned()
                }
                _ => format!("a fresh {} login was requested", drive.label()),
            },
        );
        self.login_signal.notify_one();
    }

    pub(crate) async fn wait_for_login_request(&self) {
        self.login_signal.notified().await;
    }

    pub(crate) fn take_login_request(&self) -> Option<LoginDrive> {
        LoginDrive::from_code(self.login_request.swap(0, Ordering::SeqCst))
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<Snapshot> {
        self.sender.subscribe()
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.sender.borrow().clone();
        snapshot.derive(now_millis(), &self.holidays);
        snapshot.set_storage(self.journal.is_attached(), self.database.health());
        snapshot
    }

    pub(crate) fn derive_into(&self, snapshot: &mut Snapshot, now_ms: i64) {
        snapshot.derive(now_ms, &self.holidays);
        snapshot.set_storage(self.journal.is_attached(), self.database.health());
    }

    fn update(&self, apply: impl FnOnce(&mut Snapshot, i64)) {
        let mut journalled = Vec::new();
        self.sender.send_modify(|snapshot| {
            let now = now_millis();
            let before = snapshot.events_recorded;
            apply(snapshot, now);
            snapshot.sequence += 1;
            snapshot.updated_at_ms = now;
            snapshot.uptime_seconds = (now - snapshot.started_at_ms) / 1_000;
            snapshot.phase_label = snapshot.phase.label();

            let appended = snapshot.events_recorded.saturating_sub(before) as usize;
            let start = snapshot.events.len().saturating_sub(appended);
            for event in snapshot.events.iter().skip(start) {
                journalled.push(activity::Record {
                    at_ms: event.at_ms,
                    severity: event.severity,
                    source: event.kind.source().to_owned(),
                    text: event.text.clone(),
                });
            }
        });
        for record in journalled {
            self.journal.append(record);
        }
    }

    pub(crate) fn set_phase(&self, phase: Phase, detail: impl Into<String>) {
        let detail = detail.into();
        self.update(move |snapshot, now| {
            let changed = snapshot.phase != phase;
            snapshot.phase = phase;
            snapshot.detail = detail.clone();
            if changed {
                let text = if detail.is_empty() {
                    phase.label().to_owned()
                } else {
                    format!("{}: {}", phase.label(), truncate(&detail))
                };
                let kind = if matches!(phase, Phase::AuthFailed | Phase::InstrumentsFailed) {
                    EventKind::Problem
                } else {
                    EventKind::Phase
                };
                snapshot.record(kind, text, now);
            }
        });
    }

    pub(crate) fn note(&self, kind: EventKind, text: impl Into<String>) {
        let text = text.into();
        self.update(move |snapshot, now| snapshot.record(kind, text, now));
    }

    pub(crate) fn set_catalog(&self, as_of: &str, catalog: &Catalog) {
        let view = CatalogView::from_catalog(catalog);
        let spots = catalog.spot.len();
        let ladders = catalog.report.band_chains;
        let as_of = as_of.to_owned();
        self.update(move |snapshot, now| {
            snapshot.record(
                EventKind::Catalog,
                format!("{spots} spots over {ladders} ladders for {as_of}"),
                now,
            );
            snapshot.as_of = Some(as_of);
            snapshot.catalog = Some(view);
        });
    }

    pub(crate) fn login_requested(&self) {
        self.update(|snapshot, now| {
            snapshot.login.pending = true;
            snapshot.login.totp_configured = crate::dhan_api::dhan_oauth::totp::is_configured();
            snapshot.login.browser_configured = crate::dhan_api::dhan_oauth::browser_configured();
            snapshot.login.consent_url = None;
            snapshot.login.requested_at_ms = Some(now);
            snapshot.login.attempts += 1;
            snapshot.login.last_error = None;
            snapshot.record(EventKind::Login, "login started", now);
        });
    }

    pub(crate) fn login_window_wait(&self, remaining: Option<String>) {
        self.update(move |snapshot, _| snapshot.login.waiting_for_window = remaining);
    }

    pub(crate) fn login_cached(&self, cached: Option<CachedSession>) {
        self.update(move |snapshot, _| snapshot.login.cached_session = cached);
    }

    pub(crate) fn login_consent(&self, url: &str) {
        let url = url.to_owned();
        self.update(move |snapshot, now| {
            snapshot.login.consent_url = Some(url);
            snapshot.record(EventKind::Login, "consent URL published", now);
        });
    }

    pub(crate) fn login_succeeded(&self) {
        self.update(|snapshot, now| {
            snapshot.login.pending = false;
            snapshot.login.consent_url = None;
            snapshot.login.completed_at_ms = Some(now);
            snapshot.login.last_error = None;
            snapshot.record(EventKind::Login, "login complete", now);
        });
    }

    pub(crate) fn login_failed(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.login.pending = false;
            snapshot.login.consent_url = None;
            snapshot.login.failures += 1;
            snapshot.login.last_error = Some(detail.clone());
            snapshot.record(EventKind::Problem, format!("login failed: {detail}"), now);
        });
    }

    pub(crate) fn stage_begin(&self, stage: Stage) {
        self.update(move |snapshot, now| {
            snapshot.pipeline.begin(stage, now);
            snapshot.record(EventKind::Phase, format!("{} started", stage.label()), now);
        });
    }

    pub(crate) fn stage_done(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            let already = snapshot.pipeline.status_of(stage) == Status::Done;
            snapshot.pipeline.finish(stage, detail.clone(), now);
            if !already {
                snapshot.record(EventKind::Phase, format!("{} complete", stage.label()), now);
            }
        });
    }

    pub(crate) fn stage_failed(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.pipeline.fail(stage, detail.clone(), now);
            snapshot.record(
                EventKind::Problem,
                format!("{} failed: {detail}", stage.label()),
                now,
            );
        });
    }

    pub(crate) fn stage_progress(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.progress(stage, detail.clone()));
    }

    pub(crate) fn stage_blocked(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.block(stage, detail.clone()));
    }

    pub(crate) fn stage_hold(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.hold(stage, detail.clone()));
    }

    pub(crate) fn session_reset(&self, day: &str) {
        let day = day.to_owned();
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::Reset;
            snapshot.detail =
                format!("end of day {day}; feed released, universe cleared, resources freed");
            snapshot.as_of = None;
            snapshot.catalog = None;
            snapshot.feed = FeedView::default();
            snapshot.latency.clear();
            snapshot.limits.clear_universe();
            snapshot.pipeline.reset();
            snapshot.login.consent_url = None;
            snapshot.login.waiting_for_window = None;
            snapshot.record(
                EventKind::Phase,
                format!("end-of-day reset for {day}: resources freed"),
                now,
            );
        });
    }

    pub(crate) fn feed_connected(&self) {
        self.update(|snapshot, now| {
            snapshot.phase = Phase::FeedConnected;
            snapshot.detail = String::new();
            snapshot.feed.connected = true;
            snapshot.feed.connects += 1;
            snapshot.record(EventKind::Feed, "feed connected", now);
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

    pub(crate) fn watcher_unconfigured(&self) {
        let reason = "no profile revision is active, so no box is evaluated".to_owned();
        self.update(move |snapshot, _| {
            snapshot.watcher = WatcherView {
                configured: false,
                unconfigured_reason: Some(reason.clone()),
                authorising_arm: "unconfigured",
                ..WatcherView::default()
            };
        });
    }

    pub(crate) fn watcher_evaluated(
        &self,
        arm: Arm,
        stats: WatcherStats,
        selector: SelectorSummary,
        outcome: &Evaluation,
        budget: Budget,
        committed: Money,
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
                rate_card_version: candidate.rate_card_version,
            })
            .collect();
        let exits_detail: Vec<ExitSignalView> = outcome
            .exits
            .iter()
            .take(PUBLISHED_PROPOSALS)
            .map(|signal| ExitSignalView {
                box_id: signal.box_id.to_string(),
                reason: signal.reason.label(),
                net_pnl: format_rupees(signal.net_pnl),
                realisable_net: format_rupees(signal.realisable_net),
                remaining_edge: format_rupees(signal.remaining_edge),
            })
            .collect();
        self.update(move |snapshot, _| {
            snapshot.latency.record_universe_scan(stats.last_scan_us);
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
                    + stats.monitor.expiry,
                generation,
                admitted: stats.admission.admitted,
                margin_unknown: stats.admission.margin_unknown,
                margin_pending: stats.admission.margin_pending,
                insufficient_headroom: stats.admission.insufficient_headroom,
                entries_stopped: stats.admission.entries_stopped,
                entries_stopped_reason: if stats.admission.entries_stopped {
                    Some(if stats.admission.no_authoritative_budget > 0 {
                        Blocked::NoAuthoritativeBudget.label()
                    } else {
                        Blocked::InsufficientHeadroom.label()
                    })
                } else {
                    None
                },
                margin_known: stats.margin.known,
                margin_unknown_cached: stats.margin.unknown,
                margin_hints: stats.margin.pending_hints,
                committed_reservations: stats.committed_reservations,
                base_budget: format_rupees(budget.base),
                effective_budget: format_rupees(budget.effective),
                authoritative_budget: budget.authoritative().map(format_rupees),
                committed_margin: format_rupees(committed),
                proposals_detail: proposals_detail.clone(),
                exits_detail: exits_detail.clone(),
            };
        });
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

    pub(crate) fn set_option_universe(&self, legs: usize, total: usize, messages: usize) {
        self.update(move |snapshot, _| {
            if let Some(catalog) = snapshot.catalog.as_mut() {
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PostbackOutcome {
    Stored,
    Oversized,
    Unwritable,
}

impl PostbackOutcome {
    const fn label(self) -> &'static str {
        match self {
            Self::Stored => "stored",
            Self::Oversized => "rejected as oversized",
            Self::Unwritable => "could not be written",
        }
    }
}

fn truncate(value: &str) -> String {
    const LIMIT: usize = 160;
    let single = value.replace('\n', " ");
    match single.char_indices().nth(LIMIT) {
        Some((at, _)) => format!("{}...", &single[..at]),
        None => single,
    }
}

pub(crate) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

fn rupee_string(units: i128) -> String {
    format_rupees(Money::from_units(units))
}
