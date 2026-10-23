pub(crate) mod algorithm_views;
pub(crate) mod algorithms;
pub(crate) mod build;
pub(crate) mod charges;
pub(crate) mod collector;
pub(crate) mod execution;
pub(crate) mod execution_pass;
pub(crate) mod funds;
pub(crate) mod gaps;
pub(crate) mod helper;
pub(crate) mod hub;
pub(crate) mod later;
pub(crate) mod lifecycle;
pub(crate) mod market_calendar;
pub(crate) mod missed;
pub(crate) mod opportunities;
pub(crate) mod profile_views;
pub(crate) mod profiles;
pub(crate) mod runtime;
pub(crate) mod snapshot;
pub(crate) mod sockets;
pub(crate) mod telegram;
pub(crate) mod telemetry;
pub(crate) mod views;
pub(crate) mod watcher_pass;
pub(crate) mod watcher_views;
pub(crate) mod wire;

pub(crate) use profile_views::*;
pub(crate) use snapshot::Snapshot;
pub(crate) use views::*;

use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use tokio::sync::{Notify, watch};

use crate::box_arbitrage::execution::line::{CommandLine, UpdateLine};
use crate::control::revisions::{self};
use crate::control::{self, ALGORITHMS, Algorithm, Authority, Environment, Switch};
use crate::market::calendar::Holidays;
use crate::market::session::{self, MarketState};
use crate::market::{calendar, clock};
use crate::storage::activity::{self};
use crate::storage::{Database, Journal};

pub(crate) const PUBLISHED_PROPOSALS: usize = 8;
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) const PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

pub(crate) const FEED_SILENCE_LIMIT_MS: u64 = 40_000;

#[derive(Clone)]
pub(crate) struct EngineState {
    sender: Arc<watch::Sender<Snapshot>>,
    authority: Arc<watch::Sender<Authority>>,
    login_request: Arc<AtomicU8>,
    login_signal: Arc<Notify>,
    helper_signal: Arc<Notify>,
    control_signal: Arc<Notify>,
    profile_signal: Arc<Notify>,
    execution_signal: Arc<Notify>,
    file_holidays: Arc<Holidays>,
    special: Arc<std::sync::Mutex<crate::market::calendar::Special>>,
    calendar_signal: Arc<Notify>,
    journal: Arc<Journal>,
    database: Arc<Database>,
    execution_commands: Arc<std::sync::Mutex<Option<CommandLine>>>,
    execution_updates: Arc<std::sync::Mutex<Option<UpdateLine>>>,
    order_updates: Arc<watch::Sender<Option<crate::server::engine::session::Session>>>,
    order_tail: Arc<watch::Sender<std::time::Duration>>,
    wire: Arc<wire::Wire>,
    later: Arc<later::Later>,
    built: Arc<std::sync::Mutex<build::Built>>,
    hub: Arc<hub::Hub>,
    margin_table: Arc<watch::Sender<Arc<crate::box_arbitrage::margin::table::MarginTable>>>,
    socket_clock: tokio::time::Instant,
    spots: crate::market_data::spots::SpotDesk,
}

pub(crate) fn algorithm_line(settings: &control::Settings, algorithm: Algorithm) -> String {
    let chosen = settings.algorithms.of(algorithm);
    if !chosen.on {
        return "off".to_owned();
    }
    let trades = if settings.live_for(algorithm) {
        "live"
    } else {
        "paper"
    };
    format!("on, mode {}, trading {trades}", chosen.mode.label())
}

pub(crate) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

pub(super) use crate::common::money::format_units as rupee_string;

impl EngineState {
    pub(crate) fn new() -> Self {
        let (file_holidays, special) = market_calendar::loaded();
        let holidays = calendar::current();
        println!(
            "Market calendar: {} holiday(s) in the file, {} special holiday(s) and {} special \
             session(s) from the console, weekends closed unless a special session opens them",
            file_holidays.len(),
            special.holidays.len(),
            special.sessions.len()
        );
        let settings = control::load(&control::path());
        crate::telegram::set_outbound_enabled(settings.telegram_updates);
        if settings.kill_switch {
            println!("Kill switch is ENGAGED from the last run; the engine will not cycle.");
        }
        println!(
            "Dhan token: {}.",
            crate::dhan::dhan_oauth::broker::AuthMode::describe(
                crate::dhan::dhan_oauth::broker::AuthMode::current()
            )
        );
        let market = session::state_at(clock::now_seconds(), &holidays);
        let carried = settings.run_carried(clock::ist_day_number(clock::now_seconds()));
        println!(
            "Engine run is {} from the last run; the market is {}.",
            match (settings.engine_run, carried) {
                (true, false) => "on",
                (true, true) => "on from an earlier session, so it is switched off",
                (false, _) => "off",
            },
            market.label()
        );
        let mut profiles = revisions::load(&revisions::path());
        if let Some(refusal) = profiles.refuse_invalid_active() {
            eprintln!("{refusal}; nothing is evaluated until a valid revision is applied.");
        }
        let mut initial = Snapshot::new(now_millis());
        initial.profiles_view = ProfilesView::of(&profiles);
        initial.profiles = profiles;
        initial.calendar = market_calendar::CalendarView::of(&special, file_holidays.len());
        initial.settings = settings;
        let (sender, _) = watch::channel(initial);
        for algorithm in ALGORITHMS {
            println!(
                "{} is {} from the last run.",
                algorithm.label(),
                algorithm_line(&settings, algorithm)
            );
        }
        let (authority, _) = watch::channel(Authority::of(
            &settings,
            Algorithm::BoxArbitrage,
            market,
            clock::now_seconds(),
        ));
        Self {
            sender: Arc::new(sender),
            authority: Arc::new(authority),
            login_request: Arc::new(AtomicU8::new(0)),
            login_signal: Arc::new(Notify::new()),
            helper_signal: Arc::new(Notify::new()),
            control_signal: Arc::new(Notify::new()),
            profile_signal: Arc::new(Notify::new()),
            execution_signal: Arc::new(Notify::new()),
            file_holidays: Arc::clone(&file_holidays),
            special: Arc::new(std::sync::Mutex::new(special.clone())),
            calendar_signal: Arc::new(Notify::new()),
            journal: Arc::new(Journal::detached()),
            database: Arc::new(Database::from_env()),
            execution_commands: Arc::new(std::sync::Mutex::new(None)),
            execution_updates: Arc::new(std::sync::Mutex::new(None)),
            order_updates: Arc::new(watch::channel(None).0),
            order_tail: Arc::new(watch::Sender::new(std::time::Duration::ZERO)),
            wire: Arc::new(wire::Wire::default()),
            later: Arc::new(later::Later::default()),
            built: Arc::new(std::sync::Mutex::new(build::Built::default())),
            hub: Arc::new(hub::Hub::default()),
            margin_table: Arc::new(watch::channel(Arc::default()).0),
            socket_clock: tokio::time::Instant::now(),
            spots: crate::market_data::spots::SpotDesk::default(),
        }
    }

    pub(crate) fn margin_table(
        &self,
    ) -> Arc<watch::Sender<Arc<crate::box_arbitrage::margin::table::MarginTable>>> {
        Arc::clone(&self.margin_table)
    }

    pub(crate) fn spot_desk(&self) -> crate::market_data::spots::SpotDesk {
        self.spots.clone()
    }

    pub(crate) fn database(&self) -> &Database {
        &self.database
    }

    pub(crate) fn attach_journal(&self) {
        self.journal.attach(activity::root());
        crate::collector::broker::attach(crate::collector::broker::root());
    }

    pub(crate) fn journal_sweep(&self) {
        self.journal.sweep();
    }

    pub(crate) fn switch_value(&self, switch: Switch) -> bool {
        self.sender.borrow().settings.value(switch)
    }

    pub(crate) fn authority(&self) -> watch::Receiver<Authority> {
        self.authority.subscribe()
    }

    pub(crate) fn publish_authority(&self) {
        let settings = self.sender.borrow().settings;
        self.authority.send_replace(Authority::of(
            &settings,
            Algorithm::BoxArbitrage,
            self.market_state(),
            clock::now_seconds(),
        ));
    }

    pub(crate) fn any_algorithm_on(&self) -> bool {
        self.sender.borrow().settings.algorithms.any_on()
    }

    pub(crate) fn market_state(&self) -> MarketState {
        session::state_at(clock::now_seconds(), &calendar::current())
    }

    pub(crate) fn holidays(&self) -> Arc<Holidays> {
        calendar::current()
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

    pub(crate) fn hub(&self) -> &hub::Hub {
        &self.hub
    }

    pub(crate) fn fingerprint(&self) -> (u64, u64) {
        (
            self.sender.borrow().sequence + self.later.waiting(),
            self.wire.activity(),
        )
    }

    fn defer(&self, change: impl FnOnce(&mut Snapshot) + Send + 'static) {
        self.later.push(Box::new(change));
    }

    fn update<Decided>(&self, apply: impl FnOnce(&mut Snapshot, i64) -> Decided) -> Decided {
        let mut journalled = Vec::new();
        let mut decided = None;
        self.sender.send_modify(|snapshot| {
            let now = now_millis();
            let before = snapshot.events_recorded;
            self.later.apply(snapshot);
            decided = Some(apply(snapshot, now));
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
        decided.expect("send_modify always runs the update it is given")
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
        let at = now_millis();
        self.defer(move |snapshot| snapshot.record(kind, text, at));
    }
}

pub(super) fn environment() -> Environment {
    Environment {
        browser_configured: crate::dhan::dhan_oauth::browser_configured(),
        telegram_configured: crate::telegram::Channel::is_configured(),
        live_execution_built: true,
    }
}

pub(super) fn truncate(value: &str) -> String {
    const LIMIT: usize = 160;
    let single = value.replace('\n', " ");
    match single.char_indices().nth(LIMIT) {
        Some((at, _)) => format!("{}...", &single[..at]),
        None => single,
    }
}
