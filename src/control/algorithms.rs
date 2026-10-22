use serde::{Deserialize, Serialize};

use crate::box_arbitrage::execution::records::Mode;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Algorithm {
    BoxArbitrage,
}

pub(crate) const ALGORITHMS: [Algorithm; 1] = [Algorithm::BoxArbitrage];

impl Algorithm {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::BoxArbitrage => "box_arbitrage",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        ALGORITHMS
            .into_iter()
            .find(|algorithm| algorithm.key() == key)
    }

    pub(crate) const fn live_path_built(self) -> bool {
        match self {
            Self::BoxArbitrage => true,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::BoxArbitrage => "box arbitrage",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct AlgorithmSettings {
    pub(crate) on: bool,
    #[serde(default)]
    pub(crate) mode: Mode,
}

impl AlgorithmSettings {
    const RUNNING: Self = Self {
        on: true,
        mode: Mode::Paper,
    };

    pub(crate) const fn switched_on(self, on: bool) -> Self {
        Self {
            on,
            mode: if on { self.mode } else { Mode::Paper },
        }
    }

    pub(crate) const fn with_mode(self, mode: Mode) -> Self {
        Self { on: self.on, mode }
    }

    pub(crate) const fn live_selected(self) -> bool {
        self.on && matches!(self.mode, Mode::Live)
    }
}

const fn running() -> AlgorithmSettings {
    AlgorithmSettings::RUNNING
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct Algorithms {
    #[serde(default = "running")]
    pub(crate) box_arbitrage: AlgorithmSettings,
}

impl Default for Algorithms {
    fn default() -> Self {
        Self {
            box_arbitrage: running(),
        }
    }
}

impl Algorithms {
    pub(crate) const fn of(&self, algorithm: Algorithm) -> AlgorithmSettings {
        match algorithm {
            Algorithm::BoxArbitrage => self.box_arbitrage,
        }
    }

    pub(crate) const fn with(self, algorithm: Algorithm, settings: AlgorithmSettings) -> Self {
        match algorithm {
            Algorithm::BoxArbitrage => Self {
                box_arbitrage: settings,
            },
        }
    }

    pub(crate) fn live_elsewhere(&self, algorithm: Algorithm) -> Option<Algorithm> {
        ALGORITHMS
            .into_iter()
            .find(|other| *other != algorithm && self.of(*other).live_selected())
    }

    pub(crate) fn any_on(&self) -> bool {
        ALGORITHMS.iter().any(|algorithm| self.of(*algorithm).on)
    }
}

#[cfg(test)]
#[path = "../../tests/control/algorithms.rs"]
mod tests;
