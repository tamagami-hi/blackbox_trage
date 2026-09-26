use std::collections::BTreeSet;

use serde::Serialize;

use crate::box_arbitrage::watcher::evaluator::MissedBox;
use crate::common::money::format_rupees;

pub(crate) const RECENT_MISSED: usize = 20;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct MissedRow {
    pub(crate) box_id: String,
    pub(crate) first_seen_ms: i64,
    pub(crate) touch_net: String,
    pub(crate) depth_net: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct MissedView {
    pub(crate) distinct: usize,
    pub(crate) recent: Vec<MissedRow>,
}

#[derive(Debug, Default)]
pub(crate) struct Seen {
    boxes: BTreeSet<String>,
}

impl Seen {
    pub(crate) fn first_sightings(&mut self, missed: &[MissedBox], now_ms: i64) -> Vec<MissedRow> {
        missed
            .iter()
            .filter(|found| self.boxes.insert(found.box_id.clone()))
            .map(|found| MissedRow {
                box_id: found.box_id.clone(),
                first_seen_ms: now_ms,
                touch_net: format_rupees(found.touch_net),
                depth_net: found.depth_net.map(format_rupees),
            })
            .collect()
    }

    pub(crate) fn clear(&mut self) {
        self.boxes.clear();
    }
}

impl MissedView {
    pub(crate) fn absorb(&mut self, rows: Vec<MissedRow>) {
        self.distinct += rows.len();
        for row in rows {
            self.recent.insert(0, row);
        }
        self.recent.truncate(RECENT_MISSED);
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/missed.rs"]
mod tests;
