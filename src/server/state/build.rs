use std::sync::{Arc, PoisonError};

use super::execution_pass::fill;
use super::missed::{MissedView, Seen};
use super::opportunities::{self, OpportunitiesView, Streaks};
use super::views::{StalenessView, WatcherView};
use super::watcher_pass::{WatcherReport, watcher_view};
use super::{EngineState, Snapshot, now_millis, runtime};

#[derive(Debug, Default)]
pub(crate) struct Built {
    streaks: Streaks,
    seen: Seen,
    missed: MissedView,
    report: Option<u64>,
    opportunities: Option<OpportunitiesView>,
}

impl Built {
    pub(super) fn reset(&mut self, report: Option<u64>) {
        self.streaks.clear();
        self.seen.clear();
        self.missed = MissedView::default();
        self.report = report;
        self.opportunities = None;
    }
}

impl EngineState {
    pub(crate) fn snapshot(&self) -> Snapshot {
        if self.later.pending() {
            self.update(|_, _| ());
        }
        let mut snapshot = self.sender.borrow().clone();
        self.derive_into(&mut snapshot, now_millis());
        snapshot
    }

    pub(crate) fn derive_into(&self, snapshot: &mut Snapshot, now_ms: i64) {
        self.feed_into(snapshot);
        self.depth_into(&mut snapshot.feed, now_ms);
        if let Some(report) = &*Arc::clone(&self.wire.execution.borrow()) {
            fill(&mut snapshot.execution, report);
        }
        snapshot.execution.margin_gap = super::trust::percent_gap(&self.wire.margin_gaps);
        self.watcher_into(snapshot, now_ms);
        snapshot.feed.market_data.spot_quotes = StalenessView::of_spots(&self.spots.latest());
        snapshot.derive(
            now_ms,
            &self.holidays,
            self.wire.latency.view(),
            self.wire.orders.at(now_ms.div_euclid(1_000)),
        );
        snapshot.set_storage(self.journal.is_attached(), self.database.health());
        snapshot.runtime = runtime::of(snapshot, now_ms);
    }

    pub(super) fn reset_built(&self) {
        self.wire.discard_sightings();
        let report = self.wire.watcher.borrow().number();
        self.built
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .reset(report);
    }

    fn feed_into(&self, snapshot: &mut Snapshot) {
        let wire = &self.wire;
        let feed = &mut snapshot.feed;
        feed.frames = wire.feed.frames();
        feed.bytes = wire.feed.bytes();
        feed.last_frame_at_ms = wire.feed.last_frame_at_ms();
        feed.market_data
            .absorb(wire.feed.coverage(), wire.feed.origin_ms());
        let selector = *wire.selector.borrow();
        let view = &mut snapshot.evaluation;
        view.sequence = wire.feed.capture_sequence();
        view.band = selector.band;
        view.selector_rebuilds = selector.rebuilds;
        view.recentres = selector.recentres;
        view.selector_interval_ms = selector.interval_ms;
        view.selector_cover_ms = selector.cover_ms;
        view.eligible_underlyings = selector.stats.eligible_underlyings;
        view.incomplete_windows = selector.stats.incomplete_windows;
        view.pairs = selector.stats.pairs;
        view.eligible_strikes = selector.stats.eligible_strikes;
    }

    fn watcher_into(&self, snapshot: &mut Snapshot, now_ms: i64) {
        let report = Arc::clone(&self.wire.watcher.borrow());
        let mut built = self.built.lock().unwrap_or_else(PoisonError::into_inner);
        for sighted in self.wire.sightings() {
            let rows = built.seen.first_sightings(&sighted.boxes, sighted.at_ms);
            built.missed.absorb(rows);
        }
        snapshot.missed = built.missed.clone();
        if report.number().is_some() && built.report != report.number() {
            built.report = report.number();
            built.opportunities = match &*report {
                WatcherReport::Passed(pass) => {
                    Some(built.streaks.absorb(&pass.evaluation.detected, pass.at_ms))
                }
                WatcherReport::Unconfigured { reason, .. } => Some(OpportunitiesView {
                    empty_reason: Some(reason.clone()),
                    ..OpportunitiesView::default()
                }),
                WatcherReport::Idle => None,
            };
        }
        match &*report {
            WatcherReport::Idle => {}
            WatcherReport::Unconfigured { reason, .. } => {
                snapshot.watcher = WatcherView {
                    configured: false,
                    unconfigured_reason: Some(reason.clone()),
                    authorising_arm: "unconfigured",
                    ..WatcherView::default()
                };
            }
            WatcherReport::Passed(pass) => {
                snapshot.watcher = watcher_view(pass, snapshot.margin_failure.clone(), now_ms);
            }
        }
        if let Some(view) = &built.opportunities {
            let mut qualifying = view.clone();
            if let WatcherReport::Passed(pass) = &*report
                && qualifying.rows.is_empty()
            {
                qualifying.empty_reason = Some(opportunities::empty_reason(
                    &pass.stats,
                    pass.budget,
                    pass.committed,
                    snapshot.feed_age_ms(now_ms),
                ));
            }
            snapshot.opportunities = qualifying;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/build.rs"]
mod tests;
