use std::time::Duration;

use crate::control::Switch;
use crate::market::calendar::Holidays;
use crate::market::session::{ENTRIES_CLOSE_LABEL, MARKET_CLOSE_LABEL};
use crate::market::{calendar, clock, session};
use crate::server::state::{EngineState, EventKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Edge {
    Open,
    EntriesClose,
    Close,
}

impl Edge {
    const fn label(self) -> &'static str {
        match self {
            Self::Open => "on at the open",
            Self::EntriesClose => "to draining when entries close",
            Self::Close => "off at the close",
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
    }
    (
        Edge::Open,
        session::seconds_until_next_market_open(unix_seconds, holidays),
    )
}

pub(crate) async fn run(engine: EngineState) {
    loop {
        let (edge, wait) = next_edge(clock::now_seconds(), engine.holidays());
        let wait = wait.max(1);
        println!(
            "the engine switch moves {} in {}",
            edge.label(),
            clock::describe(wait)
        );
        tokio::time::sleep(Duration::from_secs(wait as u64)).await;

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
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/schedule.rs"]
mod tests;
