use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::config::WatcherConfig;
use super::evaluator::{AdmissionCounts, AdmissionState, ArmCounts, Evaluation, Scratch, evaluate};
use super::monitor::{MonitorCounts, MonitoredBox, monitor};
use crate::control::profiles::MarginSettings;
use crate::margin::admission::Reservations;
use crate::margin::budget::{Budget, Ledger, effective};
use crate::margin::cache::{CacheStats, MarginCache};
use crate::margin::sense::Channels;
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::money::Money;
use crate::strategy::selector::{ScanPlan, Selector, SelectorSummary};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WatcherStats {
    pub(crate) evaluations: u64,
    pub(crate) coalesced: u64,
    pub(crate) heartbeats: u64,
    pub(crate) skipped_unconfigured: u64,
    pub(crate) heartbeat_ms: u64,
    pub(crate) last_scan_us: u64,
    pub(crate) newest_update_age_us: Option<u64>,
    pub(crate) proposals: usize,
    pub(crate) touch: ArmCounts,
    pub(crate) depth: ArmCounts,
    pub(crate) monitor: MonitorCounts,
    pub(crate) admission: AdmissionCounts,
    pub(crate) margin: CacheStats,
    pub(crate) committed_reservations: usize,
    pub(crate) reserved_this_pass: Money,
}

#[derive(Debug)]
pub(crate) struct Watcher {
    config: WatcherConfig,
    scratch: Scratch,
    positions: Vec<MonitoredBox>,
    margin: MarginCache,
    margin_channels: Option<Channels>,
    committed: watch::Receiver<Arc<Reservations>>,
    committed_margin: Option<Money>,
    budget: Budget,
    stats: WatcherStats,
    evaluated_sequence: u64,
    universe_version: u64,
}

impl Watcher {
    pub(crate) fn new(
        config: WatcherConfig,
        margin_settings: MarginSettings,
        committed: watch::Receiver<Arc<Reservations>>,
    ) -> Self {
        Self {
            stats: WatcherStats {
                heartbeat_ms: config.heartbeat.as_millis() as u64,
                ..WatcherStats::default()
            },
            budget: effective(&margin_settings, Ledger::default(), None),
            config,
            scratch: Scratch::default(),
            positions: Vec::new(),
            margin: MarginCache::default(),
            margin_channels: None,
            committed,
            committed_margin: None,
            evaluated_sequence: 0,
            universe_version: 0,
        }
    }

    pub(crate) fn budget(&self) -> Budget {
        self.budget
    }

    pub(crate) const fn committed_margin(&self) -> Option<Money> {
        self.committed_margin
    }

    #[cfg(test)]
    pub(crate) fn prime_margin_for_test(&mut self, required: Money) {
        use crate::margin::cache::{Estimate, Source};

        for hint in self.margin.take_hints() {
            self.margin.record(
                hint,
                Estimate::Known {
                    required,
                    observed_at_ms: 1,
                    source: Source::DhanMulti,
                },
            );
        }
    }

    pub(crate) fn attach_margin(&mut self, channels: Channels) {
        self.margin_channels = Some(channels);
    }

    fn drain_estimates(&mut self) {
        let Some(channels) = self.margin_channels.as_mut() else {
            return;
        };
        while let Ok((key, estimate)) = channels.estimates.try_recv() {
            self.margin.record(key, estimate);
        }
    }

    fn request_estimates(&mut self) {
        if self.margin_channels.is_none() {
            return;
        }
        let hints = self.margin.take_hints();
        let Some(channels) = self.margin_channels.as_ref() else {
            return;
        };
        for hint in hints {
            if channels.hints.try_send(hint).is_err() {
                return;
            }
        }
    }

    pub(crate) const fn stats(&self) -> WatcherStats {
        self.stats
    }

    pub(crate) fn evaluate_latest(
        &mut self,
        snapshot: &EvaluationSnapshot,
        plan: Option<&ScanPlan>,
        since: Instant,
        expiry_safety_active: bool,
    ) -> Evaluation {
        let started_us = elapsed_us(since);
        self.drain_estimates();
        if snapshot.universe_version != self.universe_version {
            self.margin.invalidate_universe(snapshot.universe_version);
            self.universe_version = snapshot.universe_version;
        }
        if snapshot.sequence > self.evaluated_sequence.saturating_add(1) {
            self.stats.coalesced += snapshot
                .sequence
                .saturating_sub(self.evaluated_sequence)
                .saturating_sub(1);
        }

        let committed = self.committed.borrow().clone();
        self.committed_margin = committed.committed_total();

        let mut outcome = match plan {
            Some(plan) => {
                let mut admission = AdmissionState {
                    margin: &mut self.margin,
                    committed: &committed,
                    budget: &self.budget,
                };
                evaluate(
                    snapshot,
                    plan,
                    &self.config,
                    &mut self.scratch,
                    &mut admission,
                    started_us,
                )
            }
            None => {
                self.stats.skipped_unconfigured += 1;
                Evaluation {
                    snapshot_sequence: snapshot.sequence,
                    generation: snapshot.generation,
                    newest_update_age_us: snapshot
                        .newest_update_us
                        .map(|at| started_us.saturating_sub(at)),
                    ..Evaluation::default()
                }
            }
        };

        let exits = monitor(
            snapshot,
            &self.positions,
            &self.config.exit,
            &self.config.card,
            expiry_safety_active,
        );

        self.stats.evaluations += 1;
        self.stats.last_scan_us = elapsed_us(since).saturating_sub(started_us);
        self.stats.newest_update_age_us = outcome.newest_update_age_us;
        self.stats.proposals = outcome.proposals.len();
        self.stats.touch = outcome.touch;
        self.stats.depth = outcome.depth;
        self.stats.monitor = exits.counts;
        self.stats.admission = outcome.admission;
        self.stats.margin = self.margin.stats();
        self.stats.committed_reservations = committed.len();
        self.stats.reserved_this_pass = outcome.reserved_this_pass;
        self.request_estimates();
        self.evaluated_sequence = snapshot.sequence;

        outcome.newest_update_age_us = self.stats.newest_update_age_us;
        outcome.exits = exits.signals;
        outcome
    }

    pub(crate) fn note_heartbeat(&mut self) {
        self.stats.heartbeats += 1;
    }
}

pub(crate) fn latest(
    snapshots: &mut watch::Receiver<Arc<EvaluationSnapshot>>,
) -> Arc<EvaluationSnapshot> {
    snapshots.borrow_and_update().clone()
}

pub(crate) async fn run(
    mut snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
    heartbeat_ceiling: Duration,
    mut watcher: Watcher,
    mut selector: Selector,
    since: Instant,
    mut publish: impl FnMut(&Evaluation, WatcherStats, SelectorSummary, Budget, Option<Money>),
) {
    let mut heartbeat = tokio::time::interval(heartbeat_ceiling);
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            changed = snapshots.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            _ = heartbeat.tick() => {
                if snapshots.has_changed().is_err() {
                    return;
                }
                watcher.note_heartbeat();
            }
        }

        let snapshot = latest(&mut snapshots);
        selector.reconcile(&snapshot);
        let outcome = watcher.evaluate_latest(&snapshot, selector.plan(), since, false);
        let budget = watcher.budget();
        let committed = watcher.committed_margin();
        publish(
            &outcome,
            watcher.stats(),
            selector.summary(),
            budget,
            committed,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/watcher/scheduler.rs"]
mod tests;
