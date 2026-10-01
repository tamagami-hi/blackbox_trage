use serde::Serialize;

use super::EngineState;
use crate::metrics::leads::LeadRing;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct GapView {
    pub(crate) p50: Option<String>,
    pub(crate) p90: Option<String>,
    pub(crate) samples: usize,
}

fn percent(basis_points: Option<i64>) -> Option<String> {
    basis_points.map(|basis_points| {
        let sign = if basis_points < 0 { "-" } else { "+" };
        let whole = basis_points.unsigned_abs();
        format!("{sign}{}.{:02}%", whole / 100, whole % 100)
    })
}

pub(crate) fn percent_gap(ring: &LeadRing) -> GapView {
    let lead = ring.lead();
    GapView {
        p50: percent(lead.p50),
        p90: percent(lead.p90),
        samples: lead.samples,
    }
}

impl EngineState {
    pub(crate) fn margin_gapped(&self, basis_points: i64) {
        self.wire.margin_gaps.record(basis_points);
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/gaps.rs"]
mod tests;
