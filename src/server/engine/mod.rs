pub(crate) mod cycle;
pub(crate) mod maintenance;
pub(crate) mod universe;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::watch;

use self::cycle::cycle;
use self::maintenance::{drain_day, ensure_schema};
use crate::control::Switch;
use crate::dhan_api::instruments::Catalog;
use crate::execution::holdings::Holdings;
use crate::execution::journal::journal_path;
use crate::margin::admission::Reservations;
use crate::market::clock;
use crate::market::session;
use crate::market_data::MarketState;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::telegram::{Severity, notify};

pub(crate) use self::universe::load_universe;

const RETRY_MIN: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(300);
const DISCONNECTS_BEFORE_ALERT: u64 = 5;

pub(crate) async fn run(engine: EngineState) -> Result<()> {
    let mut backoff = RETRY_MIN;
    let mut loaded_for: Option<String> = None;
    let mut market: Option<MarketState> = None;
    let mut catalog: Option<Catalog> = None;
    let mut reset_day: Option<i64> = None;
    let mut holdings: Option<(String, Holdings)> = None;

    loop {
        if engine.switch_value(Switch::Kill) {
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

        let committed = match ensure_holdings(&engine, &mut holdings).await {
            Some(committed) => committed,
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

        let wake = tokio::select! {
            result = cycle(&engine, &mut loaded_for, &mut market, &mut catalog, committed) => Wake::Cycle(result),
            day = wait_for_reset(reset_day) => Wake::Reset(day),
            () = engine.wait_for_control_change() => Wake::Control,
            () = engine.wait_for_login_request() => Wake::Login,
        };
        let outcome = match wake {
            Wake::Control => continue,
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
                drain_day(&engine, &label).await;
                holdings = None;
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
            notify(
                Severity::Problem,
                format!(
                    "the market feed has disconnected {} times; last reason: {}",
                    snapshot.feed.disconnects, snapshot.detail
                ),
            );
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
            Duration::from_secs(remaining as u64)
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
        }
    }
}

enum Wake {
    Cycle(Result<()>),
    Reset(i64),
    Control,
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
        let wait = session::seconds_until_reset(now).max(1) as u64;
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

async fn ensure_holdings(
    engine: &EngineState,
    holdings: &mut Option<(String, Holdings)>,
) -> Option<watch::Receiver<Arc<Reservations>>> {
    let day = match crate::market::ist_today() {
        Ok(day) => day,
        Err(error) => {
            eprintln!("the trading day is unreadable, so execution cannot recover: {error:#}");
            return None;
        }
    };
    if let Some((recovered_for, held)) = holdings.as_ref()
        && recovered_for == &day
    {
        return Some(held.subscribe());
    }

    match Holdings::recover(&day, &journal_path(&day)).await {
        Ok((held, recovery)) => {
            let committed = held.subscribe();
            println!("{}", recovery.describe());
            engine.execution_recovered(&recovery);
            *holdings = Some((day, held));
            Some(committed)
        }
        Err(error) => {
            let detail = format!("{error:#}");
            eprintln!("the execution journal for {day} could not be recovered: {detail}");
            engine.execution_unrecoverable(&day, detail);
            None
        }
    }
}
