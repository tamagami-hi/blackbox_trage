use std::time::Duration;

use crate::control::Switch;
use crate::market::calendar::Holidays;
use crate::market::session::{
    ENTRIES_CLOSE_LABEL, FEED_CLOSE_LABEL, MARKET_CLOSE_LABEL, RESET_LABEL,
};
use crate::market::{calendar, clock, session};
use crate::server::state::{EngineState, EventKind};
use crate::telegram::{Severity, notify};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Edge {
    Open,
    EntriesClose,
    Close,
    FeedClose,
}

impl Edge {
    const fn label(self) -> &'static str {
        match self {
            Self::Open => "on at the open",
            Self::EntriesClose => "to draining when entries close",
            Self::Close => "off at the close",
            Self::FeedClose => "past the last chance to close a box",
        }
    }
}

pub(crate) fn next_edge(unix_seconds: i64, holidays: &Holidays) -> (Edge, i64) {
    let day = clock::ist_day_number(unix_seconds);
    if calendar::is_trading_day(day, holidays) {
        if let Some(wait) = session::seconds_until_market_open(unix_seconds) {
            return (Edge::Open, wait);
        }
        if let Some(wait) = session::seconds_until_entries_close(unix_seconds) {
            return (Edge::EntriesClose, wait);
        }
        if let Some(wait) = session::seconds_until_market_close(unix_seconds) {
            return (Edge::Close, wait);
        }
        if let Some(wait) = session::feed_close_left_today(unix_seconds) {
            return (Edge::FeedClose, wait);
        }
    }
    (
        Edge::Open,
        session::seconds_until_next_market_open(unix_seconds, holidays),
    )
}

pub(crate) fn outstanding(engine: &EngineState) -> Option<String> {
    let view = engine.snapshot().execution;
    let total = view.open_boxes + view.unresolved_boxes + view.awaiting_unwind;
    (total > 0).then(|| {
        format!(
            "{} box(es) still carry exposure: {} open, {} unresolved, {} awaiting an unwind",
            total, view.open_boxes, view.unresolved_boxes, view.awaiting_unwind
        )
    })
}

pub(crate) async fn run(engine: EngineState) {
    loop {
        engine.settle_carried_run().await;
        let (edge, wait) = next_edge(clock::now_seconds(), engine.holidays());
        let wait = wait.max(1);
        println!(
            "the engine switch moves {} in {}",
            edge.label(),
            clock::describe(wait)
        );
        tokio::time::sleep(Duration::from_secs(wait as u64)).await;
        engine.settle_carried_run().await;

        let (pending, _) = next_edge(clock::now_seconds(), engine.holidays());
        if pending == edge {
            continue;
        }
        match edge {
            Edge::Open if engine.switch_value(Switch::EngineAutoStart) => {
                engine
                    .engine_run_set(true, "by auto start at the open")
                    .await;
            }
            Edge::Open => engine.publish_authority(),
            Edge::EntriesClose => {
                engine.publish_authority();
                engine.note(
                    EventKind::Phase,
                    format!(
                        "entries closed at {ENTRIES_CLOSE_LABEL}; open boxes are worked until \
                         flat before the {MARKET_CLOSE_LABEL} stop"
                    ),
                );
            }
            Edge::Close => {
                engine
                    .engine_run_set(
                        false,
                        &format!("by the {MARKET_CLOSE_LABEL} close, whoever started it"),
                    )
                    .await;
                if let Some(left) = outstanding(&engine) {
                    let detail = format!(
                        "the {MARKET_CLOSE_LABEL} drain did not finish: {left}. Exits keep being \
                         worked until {FEED_CLOSE_LABEL}"
                    );
                    engine.note(EventKind::Problem, detail.clone());
                    notify(Severity::Problem, detail);
                }
            }
            Edge::FeedClose => {
                if let Some(left) = outstanding(&engine) {
                    let detail = format!(
                        "{FEED_CLOSE_LABEL} and {left}. There is no feed left to price a close \
                         with, so this is exposure carried past the session; on a physically \
                         settled underlying it is a delivery obligation forming"
                    );
                    engine.note(EventKind::Problem, detail.clone());
                    notify(Severity::Problem, detail);
                } else {
                    engine.note(
                        EventKind::Phase,
                        format!("{FEED_CLOSE_LABEL} reached with a flat book"),
                    );
                }
            }
        }
    }
}

pub(crate) fn report_unflat_reset(engine: &EngineState, day: &str) {
    let Some(left) = outstanding(engine) else {
        return;
    };
    let detail = format!(
        "the {RESET_LABEL} reset for {day} is releasing execution while {left}. Nothing after \
         this point can close them from inside this process"
    );
    engine.note(EventKind::Problem, detail.clone());
    notify(Severity::Problem, detail);
}

#[cfg(test)]
#[path = "../../../tests/server/schedule.rs"]
mod tests;
