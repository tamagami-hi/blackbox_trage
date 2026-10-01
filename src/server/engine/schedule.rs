use crate::control::Switch;
use crate::market::calendar::Holidays;
use crate::market::session::{
    ENTRIES_CLOSE_LABEL, FEED_CLOSE_LABEL, MARKET_CLOSE_LABEL, RESET_LABEL,
};
use crate::market::{calendar, clock, session};
use crate::server::state::execution::ModeView;
use crate::server::state::{EngineState, EventKind};
use crate::telegram::{Notice, Topic};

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

async fn carries_overnight(engine: &EngineState) -> bool {
    engine
        .active_profile()
        .await
        .is_some_and(|profile| profile.execution.carry_overnight)
}

async fn held_by_choice(engine: &EngineState) -> Option<String> {
    if !carries_overnight(engine).await || engine.snapshot().watcher.expiring_open > 0 {
        return None;
    }
    outstanding(engine)
}

pub(crate) async fn run(engine: EngineState) {
    loop {
        engine.settle_carried_run().await;
        let (edge, wait) = next_edge(clock::now_seconds(), &engine.holidays());
        let wait = wait.max(1);
        println!(
            "the engine switch moves {} in {}",
            edge.label(),
            clock::describe(wait)
        );
        tokio::select! {
            () = tokio::time::sleep(crate::market::clock::wait_of(wait)) => {}
            () = engine.wait_for_calendar_change() => continue,
        }
        engine.settle_carried_run().await;

        let (pending, _) = next_edge(clock::now_seconds(), &engine.holidays());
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
            Edge::EntriesClose if engine.switch_value(Switch::EngineAutoStart) => {
                engine.publish_authority();
                engine.note(
                    EventKind::Phase,
                    format!(
                        "entries closed at {ENTRIES_CLOSE_LABEL}; open boxes are worked until \
                         flat before the {MARKET_CLOSE_LABEL} stop"
                    ),
                );
                if let Some(left) = outstanding(&engine) {
                    let next = if carries_overnight(&engine).await {
                        "boxes expiring today are closed at limits on Dhan's quote; the rest are held for the \
                         next session, as the profile's carry overnight allows"
                            .to_owned()
                    } else {
                        format!(
                            "every open box is closed at limits on Dhan's quote before the {MARKET_CLOSE_LABEL} stop"
                        )
                    };
                    Notice::info(
                        Topic::Session,
                        "entries are closed with exposure still open",
                    )
                    .fact("still open", left)
                    .next(next)
                    .send();
                }
            }
            Edge::EntriesClose => engine.publish_authority(),
            Edge::Close => {
                if engine.switch_value(Switch::EngineAutoStart) {
                    engine
                        .engine_run_set(
                            false,
                            &format!("by auto start at the {MARKET_CLOSE_LABEL} close"),
                        )
                        .await;
                } else {
                    engine.publish_authority();
                }
                summarise(&engine);
                if let Some(left) = held_by_choice(&engine).await {
                    Notice::info(Topic::Session, "boxes are held overnight")
                        .fact("held", left)
                        .next("they are carried into the next session's journal and watched there")
                        .send();
                } else if let Some(left) = outstanding(&engine) {
                    let detail = format!(
                        "the {MARKET_CLOSE_LABEL} drain did not finish: {left}. Exits keep being \
                         worked until {FEED_CLOSE_LABEL}"
                    );
                    engine.note(EventKind::Problem, detail);
                    Notice::problem(Topic::Session, "the close came before the book was flat")
                        .fact("still open", left)
                        .next(format!("exits keep being worked until {FEED_CLOSE_LABEL}"))
                        .send();
                }
            }
            Edge::FeedClose => {
                if let Some(left) = held_by_choice(&engine).await {
                    engine.note(
                        EventKind::Phase,
                        format!(
                            "{FEED_CLOSE_LABEL} reached holding {left}, by the profile's choice"
                        ),
                    );
                } else if let Some(left) = outstanding(&engine) {
                    let detail = format!(
                        "{FEED_CLOSE_LABEL} and {left}. There is no feed left to price a close \
                         with, so this is exposure carried past the session; on a physically \
                         settled underlying it is a delivery obligation forming"
                    );
                    engine.note(EventKind::Problem, detail.clone());
                    Notice::problem(Topic::Session, "exposure is being carried past the session")
                        .fact("still open", left)
                        .error(detail)
                        .next(
                            "there is no feed left to price a close; carry and settlement are \
                             yours to handle with the broker",
                        )
                        .send();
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

pub(crate) async fn report_unflat_reset(engine: &EngineState, day: &str) {
    if let Some(left) = held_by_choice(engine).await {
        engine.note(
            EventKind::Phase,
            format!("the {RESET_LABEL} reset for {day} carries {left} into the next session"),
        );
        return;
    }
    let Some(left) = outstanding(engine) else {
        return;
    };
    let detail = format!(
        "the {RESET_LABEL} reset for {day} is releasing execution while {left}. Nothing after \
         this point can close them from inside this process"
    );
    engine.note(EventKind::Problem, detail);
    Notice::problem(
        Topic::Session,
        "the end-of-day reset released execution with exposure open",
    )
    .fact("day", day)
    .fact("still open", left)
    .next("nothing inside this process can close them now; tomorrow's journal carries them")
    .send();
}

fn summarise(engine: &EngineState) {
    let view = engine.snapshot().execution;
    Notice::info(Topic::Session, format!("the {MARKET_CLOSE_LABEL} close"))
        .fact("mode at the close", view.mode)
        .fact("LIVE boxes", mode_line(&view.live))
        .fact("LIVE realised net", realised_line(&view.live))
        .fact("paper boxes", mode_line(&view.paper))
        .fact("paper realised net", realised_line(&view.paper))
        .fact("missed after fill", view.entries_missed)
        .fact("command failures", view.failures)
        .send();
}

fn mode_line(tally: &ModeView) -> String {
    format!(
        "{} sent · {} established · {} settled · {} aborted · {} unwound · {} open",
        tally.sent, tally.established, tally.settled, tally.aborted, tally.unwound, tally.open
    )
}

fn realised_line(tally: &ModeView) -> String {
    match (
        &tally.realised_net,
        &tally.realised_gains,
        &tally.realised_losses,
    ) {
        (Some(net), Some(gains), Some(losses)) => format!("{net} (+{gains} / -{losses})"),
        _ => "does not fit the money type".to_owned(),
    }
}

#[cfg(test)]
#[path = "../../../tests/server/schedule.rs"]
mod tests;
