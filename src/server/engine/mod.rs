pub(crate) mod cycle;
pub(crate) mod depth_feed;
mod hold;
pub(crate) mod maintenance;
pub(crate) mod order_updates;
pub(crate) mod recovery;
pub(crate) mod schedule;
pub(crate) mod session;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::runtime::Handle;
use tokio::sync::watch;

use self::cycle::{Universe, cycle};
use self::maintenance::{drain_day, ensure_schema};
use self::recovery::{
    Cycled, LOGIN_LOOP_EVIDENCE, LOGIN_LOOP_MILLIS, RETRY_STEPS_EVIDENCE, Recovery,
    SETTLED_EVIDENCE, SETTLED_MILLIS, Standing, recovery_of,
};
use crate::box_arbitrage::execution::carry;
use crate::box_arbitrage::execution::executioner::{
    COMMAND_CAPACITY, Executioner, run as run_executioner,
};
use crate::box_arbitrage::execution::journal::journal_path;
use crate::box_arbitrage::execution::line::CommandLine;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Record;
use crate::box_arbitrage::execution::venue::Venue;
use crate::box_arbitrage::margin::exact::{self, ExactStage};
use crate::box_arbitrage::universe::Catalog;
use crate::box_arbitrage::watcher::watchlist::Watched;
use crate::control::Switch;
use crate::dhan::depth_slots::Capacity;
use crate::dhan::depth_waiting::Waiting;
use crate::dhan::depth_ws::LiveSlots;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::orders::venue::DhanVenue;
use crate::dhan::pacing::Pacer;
use crate::market::clock;
use crate::market::session as trading_session;
use crate::market_data::MarketState;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::telegram::{Notice, Topic};

pub(crate) use crate::box_arbitrage::universe::load::load_universe;

const RETRY_MIN: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(300);
const DISCONNECTS_BEFORE_ALERT: u64 = 5;

pub(super) struct Attached<'held> {
    pub(super) pacer: &'held Pacer,
    pub(super) background: &'held Handle,
    pub(super) watchlist: &'held watch::Sender<Arc<Watched>>,
    pub(super) depth_sockets: &'held watch::Receiver<Capacity>,
    pub(super) deep_live: &'held mut watch::Receiver<LiveSlots>,
    pub(super) waiting: &'held Arc<Waiting>,
}

pub(crate) async fn run(engine: EngineState, pacer: Pacer, background: Handle) -> Result<()> {
    let mut backoff = RETRY_MIN;
    let mut failed_attempts = 0u32;
    let mut forced_login_at: Option<std::time::Instant> = None;
    let mut loaded_for: Option<String> = None;
    let mut market: Option<MarketState> = None;
    let mut catalog: Option<Catalog> = None;
    let mut reset_day: Option<i64> = None;
    let mut execution: Option<Execution> = None;

    drop(tokio::spawn(order_updates::run(
        engine.clone(),
        engine.sessions(),
    )));
    let (watchlist, watched) = watch::channel(Arc::new(Watched::default()));
    let capacity = Arc::new(watch::Sender::new(engine.depth_capacity()));
    let depth_sockets = capacity.subscribe();
    let live_slots = Arc::new(watch::Sender::new(LiveSlots::default()));
    let mut deep_live = live_slots.subscribe();
    let waiting = Arc::new(Waiting::default());
    drop(tokio::spawn(depth_feed::run(
        engine.clone(),
        engine.sessions(),
        depth_feed::Channels {
            watchlist: watched,
            capacity,
            live: live_slots,
            waiting: Arc::clone(&waiting),
        },
    )));

    loop {
        let killed = engine.switch_value(Switch::Kill);
        let draining = killed && execution.as_ref().is_some_and(Execution::holds_live);
        if killed && !draining {
            engine.halted("the kill switch is engaged; the engine will not cycle");
            loaded_for = None;
            market = None;
            catalog = None;
            tokio::select! {
                () = engine.wait_for_control_change() => continue,
                day = wait_for_reset(reset_day) => {
                    reset_day = Some(day);
                    continue;
                }
            }
        }
        ensure_schema(&engine).await;

        let channels = match ensure_execution(&engine, &mut execution, &pacer).await {
            Some(channels) => channels,
            None => {
                tokio::select! {
                    () = tokio::time::sleep(backoff) => {
                        backoff = (backoff * 2).min(RETRY_MAX);
                    }
                    day = wait_for_reset(reset_day) => reset_day = Some(day),
                }
                continue;
            }
        };

        let exposure = channels.exposure.clone();
        let wake = {
            let mut parts = Attached {
                pacer: &pacer,
                background: &background,
                watchlist: &watchlist,
                depth_sockets: &depth_sockets,
                deep_live: &mut deep_live,
                waiting: &waiting,
            };
            let universe = Universe {
                loaded_for: &mut loaded_for,
                market: &mut market,
                catalog: &mut catalog,
            };
            tokio::select! {
                cycled = cycle(&engine, universe, channels, &mut parts) => Wake::Cycle(cycled),
                day = wait_for_reset(reset_day) => Wake::Reset(day),
                () = hold::until_halt(&engine, exposure.clone()) => Wake::Halt,
                () = engine.wait_for_login_request() => Wake::Login,
            }
        };
        let cycled = match wake {
            Wake::Halt => continue,
            Wake::Login => {
                println!("A login was requested; releasing the feed and starting it now.");
                engine.feed_disconnected("a login was requested from the console");
                loaded_for = None;
                market = None;
                catalog = None;
                backoff = RETRY_MIN;
                failed_attempts = 0;
                continue;
            }
            Wake::Reset(day) => {
                reset_day = Some(day);
                let label = crate::market::clock::iso_date(day);
                println!("End-of-day reset for {label}; releasing the feed and the universe.");
                schedule::report_unflat_reset(&engine, &label).await;
                drain_day(&engine, &label).await;
                crate::collector::task::collect(&engine, &label).await;
                execution = None;
                engine.session_reset(&label);
                engine.journal_sweep();
                loaded_for = None;
                market = None;
                catalog = None;
                backoff = RETRY_MIN;
                failed_attempts = 0;
                continue;
            }
            Wake::Cycle(cycled) => cycled,
        };

        let now = clock::now_seconds();
        let standing = Standing {
            failed_attempts,
            market_open: !trading_session::market_closed(now),
            forced_login_ms_ago: forced_login_at
                .map(|at| at.elapsed().as_millis().min(i64::MAX as u128) as i64),
        };
        let recovery = recovery_of(&cycled, &standing);
        if let Cycled::Feed(ended) = &cycled {
            if ended.settled() {
                failed_attempts = 0;
                backoff = RETRY_MIN;
            } else {
                failed_attempts = failed_attempts.saturating_add(1);
            }
            if !ended.opened_the_socket() || engine.snapshot().feed.connected {
                engine.feed_disconnected(ended.detail());
            }
        } else if let Cycled::LoginFailed(detail) | Cycled::UniverseFailed(detail) = &cycled {
            eprintln!("engine cycle failed: {detail}");
            if engine.snapshot().phase != Phase::AuthFailed {
                engine.feed_disconnected(detail.clone());
            }
        }

        let snapshot = engine.snapshot();
        if snapshot.feed.disconnects == DISCONNECTS_BEFORE_ALERT
            && engine.market_state().is_tradeable()
        {
            Notice::problem(Topic::Feed, "the market feed keeps disconnecting")
                .fact("disconnects today", snapshot.feed.disconnects)
                .fact("open boxes", snapshot.execution.open_boxes)
                .error(snapshot.detail.clone())
                .next(
                    "the engine reconnects at once after a loss, and waits only after an attempt \
                     that failed to open; an open box keeps its 20-level books meanwhile",
                )
                .send();
        }

        match recovery {
            Recovery::AtOnce => {
                engine.feed_recovering();
                continue;
            }
            Recovery::FreshLogin => {
                let detail = format!(
                    "Dhan refused this session's token, so the engine logs in again before it \
                     reconnects; a second refusal within {}s stops instead \
                     ({LOGIN_LOOP_EVIDENCE})",
                    LOGIN_LOOP_MILLIS / 1_000
                );
                println!("{detail}");
                engine.note(EventKind::Feed, detail);
                forced_login_at = Some(std::time::Instant::now());
                engine.request_login(crate::server::state::LoginDrive::Scheduled);
                engine.feed_recovering();
                continue;
            }
            Recovery::StopAndAlert(detail) => {
                stop_and_alert(&engine, &detail);
                tokio::select! {
                    () = engine.wait_for_login_request() => {}
                    () = engine.wait_for_control_change() => {}
                    day = wait_for_reset(reset_day) => reset_day = Some(day),
                }
                continue;
            }
            Recovery::After(wait) => {
                let why = if matches!(&cycled, Cycled::Feed(ended) if ended.opened_the_socket()) {
                    format!(
                        "the feed opened and dropped before it had run {}s or delivered a frame, \
                         so it is flapping rather than recovering ({SETTLED_EVIDENCE})",
                        SETTLED_MILLIS / 1_000
                    )
                } else {
                    "the feed's last attempt did not open".to_owned()
                };
                let detail = format!(
                    "{why}, so the next attempt waits {}s ({RETRY_STEPS_EVIDENCE}); attempt \
                     {failed_attempts} since it last settled",
                    wait.as_secs()
                );
                println!("{detail}");
                engine.note(EventKind::Feed, detail);
                tokio::select! {
                    () = tokio::time::sleep(wait) => {}
                    () = engine.wait_for_login_request() => failed_attempts = 0,
                    () = hold::until_halt(&engine, exposure) => {}
                }
                continue;
            }
            Recovery::Backoff => {}
        }

        let parked = trading_session::feed_window_open(now) && trading_session::market_closed(now);
        let wait = if parked {
            let remaining = trading_session::seconds_until_feed_close(now).max(0);
            let detail = format!(
                "the market closed at {}, so the feed carries nothing worth reconnecting for; \
                 waiting {} for the {} close rather than retrying into a silent socket",
                trading_session::MARKET_CLOSE_LABEL,
                clock::describe(remaining),
                trading_session::FEED_CLOSE_LABEL
            );
            println!("{detail}");
            engine.note(EventKind::Feed, detail);
            crate::market::clock::wait_of(remaining)
        } else {
            println!("retrying in {}s", backoff.as_secs());
            backoff
        };

        tokio::select! {
            () = tokio::time::sleep(wait) => {
                if !parked {
                    backoff = (backoff * 2).min(RETRY_MAX);
                }
            }
            () = engine.wait_for_login_request() => {
                println!("a login was requested; retrying now");
                backoff = RETRY_MIN;
            }
            () = hold::until_halt(&engine, exposure) => {}
        }
    }
}

enum Wake {
    Cycle(Cycled),
    Reset(i64),
    Halt,
    Login,
}

fn stop_and_alert(engine: &EngineState, detail: &str) {
    eprintln!("{detail}");
    engine.feed_stopped(detail);
    Notice::problem(
        Topic::Feed,
        "the Dhan feed refused the engine and will not be retried",
    )
    .error(detail.to_owned())
    .next(
        "reconnecting cannot fix this code, so the engine waits for the operator: a login \
             from the console, or a switch change, starts it again",
    )
    .send();
}

async fn wait_for_reset(already_reset: Option<i64>) -> i64 {
    use crate::market::{clock, session};

    loop {
        let now = clock::now_seconds();
        let day = clock::ist_day_number(now);
        if session::reset_due(now) && already_reset != Some(day) {
            return day;
        }
        let wait = clock::wait_of(session::seconds_until_reset(now).max(1));
        tokio::time::sleep(wait).await;
    }
}

#[derive(Clone)]
pub(crate) struct ExecutionChannels {
    pub(crate) commands: CommandLine,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
}

struct Execution {
    day: String,
    channels: ExecutionChannels,
}

impl Execution {
    fn holds_live(&self) -> bool {
        hold::holds_live(&self.channels.exposure.borrow())
    }
}

async fn carried_into(day: &str) -> Result<Vec<Record>, String> {
    let day = day.to_owned();
    match tokio::task::spawn_blocking(move || carry::from_previous(&day)).await {
        Ok(Ok(carried)) => Ok(carried),
        Ok(Err(error)) => Err(format!("{error:#}")),
        Err(error) => Err(format!("the carry read did not finish: {error}")),
    }
}

fn venue_for(pacer: &Pacer) -> Option<Arc<dyn Venue>> {
    crate::server::state::environment()
        .live_execution_built
        .then(|| Arc::new(DhanVenue::new(pacer.clone())) as Arc<dyn Venue>)
}

async fn ensure_execution(
    engine: &EngineState,
    execution: &mut Option<Execution>,
    pacer: &Pacer,
) -> Option<ExecutionChannels> {
    let day = match crate::market::ist_today() {
        Ok(day) => day,
        Err(error) => {
            eprintln!("the trading day is unreadable, so execution cannot recover: {error:#}");
            return None;
        }
    };
    if let Some(running) = execution.as_ref()
        && running.day == day
    {
        return Some(running.channels.clone());
    }

    let carried = match carried_into(&day).await {
        Ok(carried) => carried,
        Err(detail) => {
            eprintln!("execution for {day} will not open: {detail}");
            engine.execution_unrecoverable(&day, detail);
            return None;
        }
    };

    let (published, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (commands, queue) = CommandLine::new(COMMAND_CAPACITY);
    let (staged, priced) = tokio::sync::mpsc::channel(COMMAND_CAPACITY);
    let reporting = engine.clone();
    let timing = engine.clone();
    drop(tokio::spawn(exact::run(
        ExactStage {
            client: reqwest::Client::new(),
            pacer: pacer.clone(),
            segment: ExchangeSegment::NseFno,
            timed: Arc::new(move |micros, riding| timing.quote_call_measured(micros, riding)),
        },
        (queue, staged),
        engine.spot_desk(),
        move |note| match note {
            exact::Note::Execution(detail) => reporting.note(EventKind::Execution, detail),
            exact::Note::Problem(detail) => reporting.note(EventKind::Problem, detail),
        },
    )));

    match Executioner::open(
        &day,
        journal_path(&day),
        venue_for(pacer),
        engine.authority(),
        published,
        carried,
    )
    .await
    {
        Ok((mut executioner, recovery)) => {
            println!("{}", recovery.describe());
            let card = engine
                .active_profile()
                .await
                .map(|profile| crate::common::fees::RateCard::of(&profile.tariffs));
            match executioner.reconcile(card).await {
                Ok(unresolved) => {
                    for detail in unresolved {
                        eprintln!("{detail}");
                        engine.note(EventKind::Problem, detail);
                    }
                }
                Err(error) => {
                    let detail = format!("the live boxes could not be read back: {error:#}");
                    eprintln!("{detail}");
                    engine.note(EventKind::Problem, detail);
                }
            }
            if recovery.carried > 0 {
                Notice::problem(
                    Topic::Execution,
                    "boxes were carried into today with exposure",
                )
                .fact("carried records", recovery.carried)
                .fact("open", recovery.open.len())
                .fact("unresolved", recovery.unresolved.len())
                .error(recovery.describe())
                .next("the Watcher works them like any open box once the feed is live")
                .send();
            }
            engine.execution_recovered(&recovery);
            engine.attach_execution_commands(commands.clone());
            let observer = engine.clone();
            drop(tokio::spawn(run_executioner(
                executioner,
                priced,
                move |report| observer.execution_progress(report),
            )));
            let channels = ExecutionChannels { commands, exposure };
            *execution = Some(Execution {
                day,
                channels: channels.clone(),
            });
            Some(channels)
        }
        Err(error) => {
            let detail = format!("{error:#}");
            eprintln!("the execution journal for {day} could not be recovered: {detail}");
            engine.execution_unrecoverable(&day, detail);
            None
        }
    }
}
