use std::collections::VecDeque;

use serde::Serialize;

use crate::control::Authority;
use crate::control::Settings;
use crate::control::revisions::Profiles;
use crate::control::{self, SwitchView};
use crate::market::calendar::Holidays;
use crate::market::clock;
use crate::market::session::{self};
use crate::metrics::MetricsView;
use crate::metrics::latency::LatencyView;
use crate::metrics::limits::Limits;
use crate::pipeline::{Pipeline, Status};
use crate::storage::activity::Severity;
use crate::storage::db::Health;

use super::collector::CollectorView;
use super::execution::ExecutionView;
use super::missed::MissedView;
use super::opportunities::OpportunitiesView;
use super::profile_views::ProfilesView;
use super::runtime::RuntimeView;
use super::views::{
    CatalogView, EvaluationView, Event, EventKind, FeedView, LoginView, MAX_EVENTS, MarketView,
    Phase, StorageView, WatcherView,
};
use super::{PROFILE, VERSION, environment};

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
    pub(crate) missed: MissedView,
    pub(crate) opportunities: OpportunitiesView,
    pub(crate) execution: ExecutionView,
    pub(crate) collector: CollectorView,
    pub(crate) charges: Option<crate::collector::charges::ChargeCheck>,
    pub(crate) profiles_view: ProfilesView,
    pub(crate) login: LoginView,
    pub(crate) helper: super::helper::HelperView,
    pub(crate) calendar: super::market_calendar::CalendarView,
    pub(crate) market: Option<MarketView>,
    pub(crate) metrics: Option<MetricsView>,
    pub(crate) switches: Vec<SwitchView>,
    pub(crate) algorithms: Vec<super::algorithm_views::AlgorithmView>,
    pub(crate) telegram: super::telegram::TelegramView,
    pub(crate) storage: StorageView,
    pub(crate) runtime: RuntimeView,
    #[serde(skip)]
    pub(crate) settings: Settings,
    #[serde(skip)]
    pub(crate) profiles: Profiles,
    #[serde(skip)]
    pub(crate) margin_failure: Option<String>,
    #[serde(skip)]
    pub(crate) limits: Limits,
    pub(crate) pipeline: Pipeline,
    pub(crate) events: VecDeque<Event>,
    #[serde(skip)]
    pub(crate) events_recorded: u64,
}

impl Snapshot {
    pub(super) fn new(now: i64) -> Self {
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
            missed: MissedView::default(),
            opportunities: OpportunitiesView::default(),
            execution: ExecutionView::default(),
            collector: CollectorView::default(),
            charges: None,
            profiles_view: ProfilesView::default(),
            market: None,
            metrics: None,
            switches: Vec::new(),
            algorithms: Vec::new(),
            telegram: super::telegram::TelegramView::default(),
            storage: StorageView {
                activity_journal: false,
                database: Health::Disabled,
                database_label: Health::Disabled.label(),
            },
            runtime: RuntimeView::default(),
            settings: Settings::default(),
            profiles: Profiles::default(),
            margin_failure: None,
            limits: Limits::default(),
            pipeline: Pipeline::new(),
            login: LoginView {
                totp_configured: crate::dhan::dhan_oauth::totp::is_configured(),
                browser_configured: crate::dhan::dhan_oauth::browser_configured(),
                window: crate::market::session::LOGIN_LABEL,
                ..LoginView::default()
            },
            helper: super::helper::HelperView::default(),
            calendar: super::market_calendar::CalendarView::default(),
            events: VecDeque::new(),
            events_recorded: 0,
        }
    }

    pub(super) fn record(&mut self, kind: EventKind, text: impl Into<String>, now: i64) {
        self.record_as(kind, kind.severity(), text, now);
    }

    pub(super) fn record_as(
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

    pub(crate) fn derive(
        &mut self,
        now_ms: i64,
        holidays: &Holidays,
        latency: LatencyView,
        orders_this_second: u64,
    ) {
        self.uptime_seconds = (now_ms - self.started_at_ms) / 1_000;
        let now = now_ms / 1_000;
        let state = session::state_at(now, holidays);
        self.market = Some(MarketView {
            state,
            state_label: state.label(),
            tradeable: state.is_tradeable(),
            login_window: session::LOGIN_LABEL,
            market_session: session::MARKET_LABEL,
            engine_stops_at: session::MARKET_CLOSE_LABEL,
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
            latency,
            limits: self
                .limits
                .view(now)
                .with_orders(
                    self.execution.orders_today,
                    self.execution.orders_busiest_second,
                    orders_this_second,
                )
                .with_telegram(crate::telegram::pacing::usage())
                .with_api(crate::dhan::usage::usage(now), self.helper.configured),
        });
        self.feed.market_data.age(now_ms);
        self.switches = control::view(&self.settings, &environment());
        self.algorithms = super::algorithm_views::views(self, now, holidays);
        self.telegram = super::telegram::TelegramView::current(self.settings.console_master);
        let (status, detail) = trading_stage(self);
        self.pipeline.trading(status, &detail);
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

pub(crate) fn trading_stage(snapshot: &Snapshot) -> (Status, String) {
    let watcher = &snapshot.watcher;
    if snapshot.settings.kill_switch {
        let detail = if watcher.run_state == "draining" {
            Authority::DRAINING
        } else {
            Authority::KILLED
        };
        return (Status::Blocked, detail.to_owned());
    }
    let detail = watcher.run_state_detail.unwrap_or_default().to_owned();
    match watcher.run_state {
        "running" => (
            Status::Running,
            format!("trading in {}", super::runtime::trading_mode(snapshot)),
        ),
        "draining" => (Status::Running, detail),
        "stopped" => (Status::Idle, detail),
        _ => (
            Status::Idle,
            "waiting for every upstream stage to complete".to_owned(),
        ),
    }
}
