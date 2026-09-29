pub(crate) mod cycle;
mod hold;
pub(crate) mod maintenance;
pub(crate) mod order_updates;
pub(crate) mod schedule;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::runtime::Handle;
use tokio::sync::watch;

use self::cycle::cycle;
use self::maintenance::{drain_day, ensure_schema};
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
use crate::control::Switch;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::orders::venue::DhanVenue;
use crate::dhan::pacing::Pacer;
use crate::market::clock;
use crate::market::session;
use crate::market_data::MarketState;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::telegram::{Notice, Topic};

pub(crate) use crate::box_arbitrage::universe::load::load_universe;

const RETRY_MIN: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(300);
const DISCONNECTS_BEFORE_ALERT: u64 = 5;

pub(crate) async fn run(engine: EngineState, pacer: Pacer, background: Handle) -> Result<()> {
    let mut backoff = RETRY_MIN;
    let mut loaded_for: Option<String> = None;
    let mut market: Option<MarketState> = None;
    let mut catalog: Option<Catalog> = None;
    let mut reset_day: Option<i64> = None;
    let mut execution: Option<Execution> = None;

    drop(tokio::spawn(order_updates::run(
        engine.clone(),
        engine.order_update_sessions(),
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
        let wake = tokio::select! {
            result = cycle(&engine, &mut loaded_for, &mut market, &mut catalog, channels, &pacer, &background) => Wake::Cycle(result),
            day = wait_for_reset(reset_day) => Wake::Reset(day),
            () = hold::until_halt(&engine, exposure.clone()) => Wake::Halt,
            () = engine.wait_for_login_request() => Wake::Login,
        };
        let outcome = match wake {
            Wake::Halt => continue,
            Wake::Login => {
                println!("A login was requested; releasing the feed and starting it now.");
                engine.feed_disconnected("a login was requested from the console");
                loaded_for = None;
                market = None;
                catalog = None;
                backoff = RETRY_MIN;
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
                continue;
            }
            Wake::Cycle(outcome) => outcome,
        };

        match outcome {
            Ok(()) => {
                if engine.snapshot().feed.connected {
                    engine.feed_disconnected("the feed closed cleanly");
                }
                backoff = RETRY_MIN;
            }
            Err(error) => {
                let detail = format!("{error:#}");
                eprintln!("engine cycle failed: {detail}");
                if engine.snapshot().phase != Phase::AuthFailed {
                    engine.feed_disconnected(detail);
                }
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
                .next(format!(
                    "the engine keeps reconnecting, backing off to {}s; an open box cannot be \
                     priced for an exit while the feed is down",
                    RETRY_MAX.as_secs()
                ))
                .send();
        }

        let now = clock::now_seconds();
        let parked = session::feed_window_open(now) && session::market_closed(now);
        let wait = if parked {
            let remaining = session::seconds_until_feed_close(now).max(0);
            let detail = format!(
                "the market closed at {}, so the feed carries nothing worth reconnecting for; \
                 waiting {} for the {} close rather than retrying into a silent socket",
                session::MARKET_CLOSE_LABEL,
                clock::describe(remaining),
                session::FEED_CLOSE_LABEL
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
    Cycle(Result<()>),
    Reset(i64),
    Halt,
    Login,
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
    drop(tokio::spawn(exact::run(
        ExactStage {
            client: reqwest::Client::new(),
            pacer: pacer.clone(),
            segment: ExchangeSegment::NseFno,
        },
        queue,
        staged,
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
