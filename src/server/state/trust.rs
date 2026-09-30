use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use super::{EngineState, now_millis};
use crate::market_data::state::TouchTally;
use crate::metrics::leads::{Lead, LeadRing};
use crate::metrics::rates::SecondCount;

#[derive(Debug, Default)]
pub(crate) struct TouchCells {
    depth_rate: SecondCount,
    main_rate: SecondCount,
    depth_touches: AtomicU64,
    main_touches: AtomicU64,
    matched: AtomicU64,
    missed_by_depth: AtomicU64,
    missed_by_main: AtomicU64,
    leads: LeadRing,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct RealTimeView {
    pub(crate) compared: usize,
    pub(crate) depth_updates_last_second: u64,
    pub(crate) main_updates_last_second: u64,
    pub(crate) depth_touches: u64,
    pub(crate) main_touches: u64,
    pub(crate) matched: u64,
    pub(crate) missed_by_depth: u64,
    pub(crate) missed_by_main: u64,
    pub(crate) lead_us: Lead,
}

impl TouchCells {
    pub(crate) fn counted(&self, tally: &TouchTally, second: i64) {
        self.depth_rate.add(tally.depth_updates, second);
        self.main_rate.add(tally.main_updates, second);
        for (cell, count) in [
            (&self.depth_touches, tally.depth_touches),
            (&self.main_touches, tally.main_touches),
            (&self.matched, tally.matched),
            (&self.missed_by_depth, tally.missed_by_depth),
            (&self.missed_by_main, tally.missed_by_main),
        ] {
            if count > 0 {
                cell.fetch_add(count, Ordering::Relaxed);
            }
        }
        for lead in &tally.leads_us {
            self.leads.record(*lead);
        }
    }

    pub(crate) fn view(&self, second: i64, compared: usize) -> RealTimeView {
        RealTimeView {
            compared,
            depth_updates_last_second: self.depth_rate.last_second(second),
            main_updates_last_second: self.main_rate.last_second(second),
            depth_touches: self.depth_touches.load(Ordering::Relaxed),
            main_touches: self.main_touches.load(Ordering::Relaxed),
            matched: self.matched.load(Ordering::Relaxed),
            missed_by_depth: self.missed_by_depth.load(Ordering::Relaxed),
            missed_by_main: self.missed_by_main.load(Ordering::Relaxed),
            lead_us: self.leads.lead(),
        }
    }
}

impl EngineState {
    pub(crate) fn touched(&self, tally: &TouchTally) {
        self.wire
            .touches
            .counted(tally, now_millis().div_euclid(1_000));
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/trust.rs"]
mod tests;
