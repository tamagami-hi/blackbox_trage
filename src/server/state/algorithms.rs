use crate::control::Settings;
use crate::control::algorithm_refusals::{self, Change, Holdings, Moment};
use crate::control::algorithms::{Algorithm, AlgorithmSettings};
use crate::market::{calendar, clock};

use super::EngineState;

pub(crate) fn decide(
    settings: &Settings,
    algorithm: Algorithm,
    change: Change,
    moment: &Moment<'_>,
    holdings: Holdings,
) -> Result<Option<Settings>, String> {
    let current = settings.algorithms.of(algorithm);
    let wanted = match change {
        Change::On(on) => current.switched_on(on),
        Change::Mode(mode) => current.with_mode(mode),
    };
    if wanted == current {
        return Ok(None);
    }
    if let Some(reason) = algorithm_refusals::refusal(settings, algorithm, change, moment, holdings)
    {
        return Err(reason);
    }
    Ok(Some(Settings {
        algorithms: settings.algorithms.with(algorithm, wanted),
        ..*settings
    }))
}

fn announcement(algorithm: Algorithm, change: Change) -> String {
    match change {
        Change::On(on) => format!(
            "{} switched {}",
            algorithm.label(),
            if on { "on" } else { "off" }
        ),
        Change::Mode(mode) => format!("{}'s mode set to {}", algorithm.label(), mode.label()),
    }
}

impl EngineState {
    pub(crate) fn algorithm_holdings(&self) -> Holdings {
        let execution = self.snapshot().execution;
        Holdings {
            paper: execution.paper.open,
            live: execution.live.open,
        }
    }

    pub(crate) async fn algorithm_set(
        &self,
        algorithm: Algorithm,
        change: Change,
    ) -> Result<AlgorithmSettings, String> {
        let settings = self.sender.borrow().settings;
        let moment = Moment {
            unix_seconds: clock::now_seconds(),
            holidays: &calendar::current(),
        };
        let decided = decide(
            &settings,
            algorithm,
            change,
            &moment,
            self.algorithm_holdings(),
        )?;
        let Some(updated) = decided else {
            return Ok(settings.algorithms.of(algorithm));
        };
        self.persist(updated, announcement(algorithm, change))
            .await?;
        Ok(updated.algorithms.of(algorithm))
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/algorithms.rs"]
mod tests;
