use serde::Serialize;

use crate::box_arbitrage::execution::records::Mode;
use crate::control::algorithm_refusals::{self, Change, Holdings, Moment};
use crate::control::algorithms::{ALGORITHMS, Algorithm};
use crate::market::calendar::Holidays;

use super::Snapshot;

pub(crate) const PAGES: [&str; 2] = ["controls", "telemetry"];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Effective {
    Off,
    Paper,
    Armed,
    Live,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct HoldsView {
    pub(crate) paper: usize,
    pub(crate) live: usize,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct PnlView {
    pub(crate) paper: Option<String>,
    pub(crate) live: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct AlgorithmView {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) on: bool,
    pub(crate) mode: Mode,
    pub(crate) effective: Effective,
    pub(crate) state: String,
    pub(crate) holds: HoldsView,
    pub(crate) pnl: PnlView,
    pub(crate) pages: Vec<&'static str>,
    pub(crate) on_refusal: Option<String>,
    pub(crate) mode_refusal: Option<String>,
}

pub(crate) fn effective_of(snapshot: &Snapshot, algorithm: Algorithm) -> Effective {
    let chosen = snapshot.settings.algorithms.of(algorithm);
    if !chosen.on {
        return Effective::Off;
    }
    match (chosen.mode, snapshot.settings.live_trading) {
        (Mode::Paper, _) => Effective::Paper,
        (Mode::Live, false) => Effective::Armed,
        (Mode::Live, true) => Effective::Live,
    }
}

fn state_of(snapshot: &Snapshot, effective: Effective, holds: HoldsView) -> String {
    if effective == Effective::Off {
        return "off".to_owned();
    }
    let open = holds.paper + holds.live;
    match snapshot.watcher.run_state {
        "draining" => format!("closing · {open} open"),
        _ if snapshot.settings.kill_switch => "halted".to_owned(),
        "running" => match effective {
            Effective::Live => "running · live".to_owned(),
            Effective::Armed => "armed · paper (Live Trading is off)".to_owned(),
            Effective::Paper | Effective::Off => "running · paper".to_owned(),
        },
        _ => "stopped".to_owned(),
    }
}

fn view_of(snapshot: &Snapshot, algorithm: Algorithm, moment: &Moment<'_>) -> AlgorithmView {
    let chosen = snapshot.settings.algorithms.of(algorithm);
    let holds = HoldsView {
        paper: snapshot.execution.paper.open,
        live: snapshot.execution.live.open,
    };
    let holdings = Holdings {
        paper: holds.paper,
        live: holds.live,
    };
    let refused = |change| {
        algorithm_refusals::refusal(&snapshot.settings, algorithm, change, moment, holdings)
    };
    let other_mode = match chosen.mode {
        Mode::Paper => Mode::Live,
        Mode::Live => Mode::Paper,
    };
    let effective = effective_of(snapshot, algorithm);
    let unrealised = &snapshot.watcher.marks.unrealised;
    AlgorithmView {
        key: algorithm.key(),
        label: algorithm.label(),
        on: chosen.on,
        mode: chosen.mode,
        effective,
        state: state_of(snapshot, effective, holds),
        holds,
        pnl: PnlView {
            paper: unrealised.paper.clone(),
            live: unrealised.live.clone(),
        },
        pages: if chosen.on {
            PAGES.to_vec()
        } else {
            Vec::new()
        },
        on_refusal: refused(Change::On(!chosen.on)),
        mode_refusal: refused(Change::Mode(other_mode)),
    }
}

pub(crate) fn views(
    snapshot: &Snapshot,
    unix_seconds: i64,
    holidays: &Holidays,
) -> Vec<AlgorithmView> {
    let moment = Moment {
        unix_seconds,
        holidays,
    };
    ALGORITHMS
        .into_iter()
        .map(|algorithm| view_of(snapshot, algorithm, &moment))
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/server/state/algorithm_views.rs"]
mod tests;
