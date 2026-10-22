use super::algorithms::Algorithm;
use super::switches::Settings;
use crate::box_arbitrage::execution::records::Mode;
use crate::market::calendar::Holidays;
use crate::market::session;

pub(crate) const KILLED: &str = "the kill switch is engaged";
pub(crate) const LOCKED: &str =
    "locked from 08:45 to 15:45 IST on a trading day: choose the day's algorithms outside it";
pub(crate) const SWITCHED_OFF: &str = "switch the algorithm on first";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Change {
    On(bool),
    Mode(Mode),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Holdings {
    pub(crate) paper: usize,
    pub(crate) live: usize,
}

impl Holdings {
    const fn total(self) -> usize {
        self.paper + self.live
    }
}

pub(crate) struct Moment<'held> {
    pub(crate) unix_seconds: i64,
    pub(crate) holidays: &'held Holidays,
}

pub(crate) fn refusal(
    settings: &Settings,
    algorithm: Algorithm,
    change: Change,
    moment: &Moment<'_>,
    holdings: Holdings,
) -> Option<String> {
    if settings.kill_switch {
        return Some(KILLED.to_owned());
    }
    let chosen = settings.algorithms.of(algorithm);
    match change {
        Change::On(on) => on_refusal(on, moment, holdings),
        Change::Mode(_) if !chosen.on => Some(SWITCHED_OFF.to_owned()),
        Change::Mode(Mode::Paper) => None,
        Change::Mode(Mode::Live) => live_refusal(settings, algorithm),
    }
}

fn on_refusal(on: bool, moment: &Moment<'_>, holdings: Holdings) -> Option<String> {
    if session::algorithms_locked(moment.unix_seconds, moment.holidays) {
        return Some(LOCKED.to_owned());
    }
    if !on && holdings.total() > 0 {
        return Some(format!(
            "holds {} {}, {} live: close them first",
            holdings.total(),
            if holdings.total() == 1 {
                "box"
            } else {
                "boxes"
            },
            holdings.live
        ));
    }
    None
}

fn live_refusal(settings: &Settings, algorithm: Algorithm) -> Option<String> {
    if !algorithm.live_path_built() {
        return Some(format!("no live path is built for {}", algorithm.label()));
    }
    settings.algorithms.live_elsewhere(algorithm).map(|other| {
        format!(
            "{} is live: only one algorithm at a time for now (rows 110, 111)",
            other.label()
        )
    })
}

#[cfg(test)]
#[path = "../../tests/control/algorithm_refusals.rs"]
mod tests;
