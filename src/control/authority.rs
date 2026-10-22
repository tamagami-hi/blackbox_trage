use super::algorithms::Algorithm;
use super::switches::Settings;
use crate::market::clock;
use crate::market::session::{self, MarketState};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Drain {
    Killed,
    EntriesClosed,
    Halting,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum RunState {
    Running,
    Draining(Drain),
    #[default]
    Stopped,
}

impl RunState {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Draining(_) => "draining",
            Self::Stopped => "stopped",
        }
    }

    pub(crate) const fn detail(self) -> Option<&'static str> {
        match self {
            Self::Running => None,
            Self::Draining(Drain::Killed) => Some(
                "the kill switch is engaged with live exposure open, so the book is being \
                 closed at whatever the market gives before the engine halts",
            ),
            Self::Draining(Drain::EntriesClosed) => Some(
                "auto start closed entries at 15:20; open boxes are being closed before its \
                 15:30 stop",
            ),
            Self::Draining(Drain::Halting) => {
                Some("the engine is stopping, so open boxes are being closed before it halts")
            }
            Self::Stopped => Some("the engine is stopped; nothing is evaluated or dispatched"),
        }
    }

    pub(crate) const fn admits_entries(self) -> bool {
        matches!(self, Self::Running)
    }

    pub(crate) const fn admits_exits(self) -> bool {
        !matches!(self, Self::Stopped)
    }

    pub(crate) const fn closes_unconditionally(self) -> bool {
        matches!(self, Self::Draining(_))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Authority {
    pub(crate) killed: bool,
    pub(crate) running: bool,
    pub(crate) entries_open: bool,
    pub(crate) live_permitted: bool,
}

impl Authority {
    pub(crate) const KILLED: &'static str =
        "the kill switch is engaged and the book is flat, so every command is refused";
    pub(crate) const STOPPED: &'static str =
        "the engine is stopped, so nothing is evaluated and no order is proposed";
    pub(crate) const DRAINING: &'static str =
        "the engine is draining, so an entry is refused while the open boxes are closed";

    pub(crate) fn of(
        settings: &Settings,
        algorithm: Algorithm,
        market: MarketState,
        unix_seconds: i64,
    ) -> Self {
        let running = settings.algorithms.of(algorithm).on
            && settings.engine_run
            && !settings.run_carried(clock::ist_day_number(unix_seconds))
            && market.is_tradeable()
            && !settings.kill_switch;
        let entries_clock = !settings.engine_auto_start || session::entries_open(unix_seconds);
        Self {
            killed: settings.kill_switch,
            running,
            entries_open: running && entries_clock,
            live_permitted: settings.live_for(algorithm),
        }
    }

    pub(crate) const fn state(&self, exposed: bool, live_exposed: bool) -> RunState {
        if self.killed {
            if live_exposed {
                return RunState::Draining(Drain::Killed);
            }
            return RunState::Stopped;
        }
        if self.entries_open {
            return RunState::Running;
        }
        if !exposed {
            return RunState::Stopped;
        }
        if self.running {
            RunState::Draining(Drain::EntriesClosed)
        } else {
            RunState::Draining(Drain::Halting)
        }
    }
}

#[cfg(test)]
#[path = "../../tests/control/authority.rs"]
mod tests;
