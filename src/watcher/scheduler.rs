use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::config::{SessionClock, WatcherConfig};
use super::dispatch::Dispatch;
use super::evaluator::{AdmissionState, Evaluation, Scratch, evaluate};
use super::monitor::{MonitoredBox, locate, monitor};
pub(crate) use super::stats::WatcherStats;
use crate::control::profiles::MarginSettings;
use crate::control::{Authority, RunState};
use crate::execution::line::{CommandLine, InFlight};
use crate::execution::orders::{Command, Exposure, ResidualBox};
use crate::margin::admission::Reservations;
use crate::margin::budget::{Budget, Ledger, effective};
use crate::margin::cache::MarginCache;
use crate::margin::sense::Channels;
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::box_math::{BOX_LEGS, Forced};
use crate::strategy::money::Money;
use crate::strategy::selector::{ScanPlan, Selector, SelectorSummary};

#[derive(Debug)]
pub(crate) struct Watcher {
    config: WatcherConfig,
    scratch: Scratch,
    positions: Vec<MonitoredBox>,
    residual: Vec<(ResidualBox, [usize; BOX_LEGS])>,
    margin: MarginCache,
    margin_channels: Option<Channels>,
    authority: watch::Receiver<Authority>,
    committed: watch::Receiver<Arc<Reservations>>,
    exposure: watch::Receiver<Arc<Exposure>>,
    line: CommandLine,
    in_flight: InFlight,
    clock: Option<SessionClock>,
    committed_margin: Option<Money>,
    margin_settings: MarginSettings,
    budget: Budget,
    stats: WatcherStats,
    evaluated_sequence: u64,
    universe_version: u64,
}

impl Watcher {
    pub(crate) fn new(
        config: WatcherConfig,
        margin_settings: MarginSettings,
        authority: watch::Receiver<Authority>,
        committed: watch::Receiver<Arc<Reservations>>,
        exposure: watch::Receiver<Arc<Exposure>>,
        line: CommandLine,
    ) -> Self {
        Self {
            stats: WatcherStats {
                heartbeat_ms: config.heartbeat.as_millis() as u64,
                ..WatcherStats::default()
            },
            budget: effective(&margin_settings, Ledger::default(), None),
            margin_settings,
            config,
            scratch: Scratch::default(),
            positions: Vec::new(),
            residual: Vec::new(),
            margin: MarginCache::default(),
            margin_channels: None,
            authority,
            committed,
            exposure,
            line,
            in_flight: InFlight::default(),
            clock: None,
            committed_margin: None,
            evaluated_sequence: 0,
            universe_version: 0,
        }
    }

    pub(crate) fn stance(&mut self) -> RunState {
        let authority = *self.authority.borrow_and_update();
        let exposure = self.exposure.borrow();
        authority.state(exposure.exposed(), exposure.live)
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
        state: RunState,
    ) -> Evaluation {
        let started_us = elapsed_us(since);
        self.stats.run_state = state;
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

        let exposure = self.exposure.borrow().clone();
        let committed = self.committed.borrow().clone();
        self.budget = effective(&self.margin_settings, exposure.realised, None);
        self.committed_margin = committed.committed_total();
        self.in_flight = self.line.in_flight(exposure.processed);
        self.resolve_positions(snapshot, &exposure);
        self.residual.clear();
        for residual in &exposure.residual {
            if let Some(legs) = locate(snapshot, residual.security_ids) {
                self.residual.push((residual.clone(), legs));
            }
        }

        let past_close_by = self.past_close_by();
        self.stats.past_close_by = past_close_by;
        let mut outcome = match plan {
            Some(plan) if state.admits_entries() && !past_close_by => {
                let mut admission = AdmissionState {
                    margin: &mut self.margin,
                    committed: &committed,
                    budget: &self.budget,
                    in_flight: &self.in_flight,
                };
                evaluate(
                    snapshot,
                    plan,
                    &self.config,
                    &mut self.scratch,
                    &mut admission,
                    &exposure,
                    started_us,
                )
            }
            found => {
                if found.is_none() {
                    self.stats.skipped_unconfigured += 1;
                } else if state.admits_entries() {
                    self.stats.entries_after_close_by += 1;
                } else {
                    self.stats.entries_drained += 1;
                }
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

        let mut exits = monitor(
            snapshot,
            &self.positions,
            &self.config.exit,
            &self.config.card,
            if state.closes_unconditionally() {
                Forced::Drain
            } else {
                Forced::No
            },
        );

        let signalled = exits.signals.len();
        exits
            .signals
            .retain(|signal| !self.in_flight.holds_exit(&signal.intent));

        self.stats.evaluations += 1;
        self.stats.last_scan_us = elapsed_us(since).saturating_sub(started_us);
        self.stats.evaluation_us = Some(self.stats.last_scan_us);
        self.stats.newest_update_age_us = outcome.newest_update_age_us;
        self.stats.proposals = outcome.proposals.len();
        self.stats.touch = outcome.touch;
        self.stats.depth = outcome.depth;
        self.stats.monitor = exits.counts;
        self.stats.admission = outcome.admission;
        self.stats.duplication = outcome.duplication;
        self.stats.margin = self.margin.stats();
        self.stats.committed_reservations = committed.len();
        self.stats.reserved_this_pass = outcome.reserved_this_pass;
        self.stats.in_flight_entries = self.in_flight.entries.len();
        self.stats.in_flight_exits = self.in_flight.exits.len();
        self.stats.in_flight_unwinds = self.in_flight.unwinds.len();
        self.stats.in_flight_margin = self.in_flight.margin;
        self.stats.exits_held = signalled - exits.signals.len();
        self.stats.commands_dropped = self.in_flight.dropped;
        self.request_estimates();
        self.evaluated_sequence = snapshot.sequence;

        outcome.newest_update_age_us = self.stats.newest_update_age_us;
        outcome.exits = exits.signals;
        outcome
    }

    pub(crate) fn note_heartbeat(&mut self) {
        self.stats.heartbeats += 1;
    }

    pub(crate) const fn note_clock(&mut self, clock: SessionClock) {
        self.clock = Some(clock);
    }

    fn past_close_by(&self) -> bool {
        self.clock
            .is_some_and(|clock| clock.minute >= self.config.close_by_minute)
    }

    pub(crate) const fn note_selector(&mut self, micros: u64) {
        self.stats.selector_us = Some(micros);
    }

    pub(crate) fn note_stopped(&mut self, sequence: u64, state: RunState) {
        self.stats.skipped_stopped += 1;
        self.stats.selector_us = None;
        self.stats.evaluation_us = None;
        self.stats.run_state = state;
        self.evaluated_sequence = sequence;
    }

    pub(crate) fn unwindable(&self, dispatch: &Dispatch) -> Vec<(ResidualBox, [usize; BOX_LEGS])> {
        self.residual
            .iter()
            .filter(|(residual, _)| residual.requested || dispatch.unwinds_without_asking())
            .filter(|(residual, _)| !self.in_flight.holds_unwind(&residual.intent))
            .cloned()
            .collect()
    }

    fn resolve_positions(&mut self, snapshot: &EvaluationSnapshot, exposure: &Exposure) {
        self.positions.clear();
        if exposure.positions.is_empty() {
            return;
        }
        for held in &exposure.positions {
            if let Some(legs) = locate(snapshot, held.security_ids) {
                let expiring = match (self.clock, held.expiry_day) {
                    (Some(clock), Some(expiry)) => {
                        clock.inside_expiry_window(expiry, self.config.expiry_safety_minutes)
                    }
                    _ => false,
                };
                self.positions.push(MonitoredBox {
                    intent: Arc::clone(&held.intent),
                    position: held.position,
                    legs,
                    security_ids: held.security_ids,
                    expiring,
                });
            }
        }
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
    dispatch: Dispatch,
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
        let state = watcher.stance();
        if !state.admits_exits() {
            watcher.note_stopped(snapshot.sequence, state);
            publish(
                &Evaluation::default(),
                watcher.stats(),
                selector.summary(),
                watcher.budget(),
                watcher.committed_margin(),
            );
            continue;
        }
        watcher.note_clock(SessionClock::at(crate::market::clock::now_seconds()));
        let reconciling = Instant::now();
        selector.reconcile(&snapshot);
        watcher.note_selector(elapsed_us(reconciling));
        let mut outcome = watcher.evaluate_latest(&snapshot, selector.plan(), since, state);
        let tick_at = snapshot
            .newest_update_us
            .map(|at| since + Duration::from_micros(at));
        for candidate in &outcome.proposals {
            if let Some(mut order) = dispatch.entry(&snapshot, candidate) {
                order.tick_at = tick_at;
                if dispatch.send(Command::Enter(Box::new(order)))
                    && let Some(tick_at) = tick_at
                {
                    outcome.signalled_us.push(elapsed_us(tick_at));
                }
            }
        }
        for signal in &outcome.exits {
            dispatch.send(Command::Exit(Box::new(dispatch.exit(signal))));
        }
        for (residual, legs) in &watcher.unwindable(&dispatch) {
            if let Some(order) = dispatch.unwind(&snapshot, residual, *legs) {
                dispatch.send(Command::Unwind(Box::new(order)));
            }
        }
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
#[path = "../../tests/watcher/scheduler/mod.rs"]
mod tests;
