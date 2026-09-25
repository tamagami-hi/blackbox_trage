use std::sync::Arc;
use std::time::Instant;

use tokio::sync::watch;

use super::config::{SessionClock, WatcherConfig};
use super::evaluator::{AdmissionState, Evaluation, Scratch, evaluate};
use super::monitor::{DrainScope, MonitoredBox, locate, monitor};
use super::pending::{Settling, Unconfirmed};
pub(crate) use super::stats::WatcherStats;
use crate::control::authority::Drain;
use crate::control::profiles::MarginSettings;
use crate::control::{Authority, RunState};
use crate::execution::line::{CommandLine, InFlight};
use crate::execution::orders::{Exposure, ResidualBox};
use crate::margin::admission::MarginRead;
use crate::margin::budget::{Budget, Ledger, effective};
use crate::margin::table::MarginTable;
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::box_math::BOX_LEGS;
use crate::strategy::money::Money;
use crate::strategy::selector::ScanPlan;

pub(crate) const STALE_REFRESHES: i64 = 3;

pub(crate) fn stale_after(refresh_seconds: u32) -> Option<i64> {
    (refresh_seconds > 0).then(|| i64::from(refresh_seconds) * 1_000 * STALE_REFRESHES)
}

#[derive(Debug)]
pub(crate) struct Watcher {
    config: WatcherConfig,
    scratch: Scratch,
    positions: Vec<MonitoredBox>,
    residual: Vec<(ResidualBox, [usize; BOX_LEGS])>,
    unconfirmed: Unconfirmed,
    margin: watch::Receiver<Arc<MarginTable>>,
    authority: watch::Receiver<Authority>,
    exposure: watch::Receiver<Arc<Exposure>>,
    line: CommandLine,
    in_flight: InFlight,
    clock: Option<SessionClock>,
    wall: fn() -> i64,
    committed_margin: Option<Money>,
    margin_settings: MarginSettings,
    budget_since_ms: i64,
    realised_before_today: Option<Ledger>,
    budget: Budget,
    stats: WatcherStats,
    evaluated_sequence: u64,
}

impl Watcher {
    pub(crate) fn new(
        config: WatcherConfig,
        margin_settings: MarginSettings,
        authority: watch::Receiver<Authority>,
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
            budget_since_ms: i64::MIN,
            realised_before_today: Some(Ledger::default()),
            config,
            scratch: Scratch::default(),
            positions: Vec::new(),
            residual: Vec::new(),
            unconfirmed: Unconfirmed::default(),
            margin: watch::channel(Arc::new(MarginTable::default())).1,
            authority,
            exposure,
            line,
            in_flight: InFlight::default(),
            clock: None,
            wall: crate::market::clock::now_seconds,
            committed_margin: None,
            evaluated_sequence: 0,
        }
    }

    pub(crate) const fn accumulating(
        mut self,
        since_ms: i64,
        before_today: Option<Ledger>,
    ) -> Self {
        self.budget_since_ms = since_ms;
        self.realised_before_today = before_today;
        self.stats.budget_since_ms = Some(since_ms);
        self
    }

    pub(crate) const fn for_revision(mut self, revision: Option<u64>) -> Self {
        self.stats.revision = revision;
        self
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
    pub(crate) fn prime_margin_for_test(
        &mut self,
        snapshot: &EvaluationSnapshot,
        plan: &ScanPlan,
        per_lot: Money,
    ) {
        use crate::margin::table::{Entry, key_space};

        let keys = key_space(
            snapshot,
            plan,
            &self.config.directions(),
            self.config.product,
        );
        let table = keys
            .into_iter()
            .fold(MarginTable::default().sized(0), |table, (key, _)| {
                table.recorded(
                    key,
                    Entry::Measured {
                        per_lot,
                        observed_at_ms: 1,
                    },
                )
            });
        self.margin = watch::channel(Arc::new(table)).1;
    }

    pub(crate) fn with_margin(mut self, table: watch::Receiver<Arc<MarginTable>>) -> Self {
        self.margin = table;
        self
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
        let now_ms = (self.wall)().saturating_mul(1_000);
        let stale_ms = stale_after(self.margin_settings.refresh_seconds);
        let table = Arc::clone(&self.margin.borrow());
        if snapshot.sequence > self.evaluated_sequence.saturating_add(1) {
            self.stats.coalesced += snapshot
                .sequence
                .saturating_sub(self.evaluated_sequence)
                .saturating_sub(1);
        }

        let exposure = self.exposure.borrow().clone();
        let committed = Arc::clone(&exposure.reservations);
        let counted = Ledger::of_since(&exposure.realised_log, self.budget_since_ms)
            .zip(self.realised_before_today)
            .and_then(|(today, before)| today.plus(before));
        let uses_ledger = self.margin_settings.increase_with_realised_profit
            || self.margin_settings.decrease_with_realised_loss;
        self.stats.budget_realised = counted;
        self.budget = match counted {
            Some(counted) => effective(&self.margin_settings, counted, None),
            None if uses_ledger => {
                effective(&self.margin_settings, Ledger::default(), None).without_known_ledger()
            }
            None => effective(&self.margin_settings, Ledger::default(), None),
        };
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
                    margin: MarginRead {
                        table: &table,
                        now_ms,
                        stale_ms,
                        lots: self.config.lot_multiplier,
                        pad_percent: self.margin_settings.pad_percent,
                    },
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
            &self.config.per_unit,
            &self.config.card,
            self.drain_scope(state, past_close_by),
        );
        self.stats.held_overnight = if state.closes_unconditionally() {
            exits.counts.carried
        } else {
            0
        };
        self.stats.expiring_open = self
            .positions
            .iter()
            .filter(|held| held.expires_today)
            .count();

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
        self.stats.margin = table.coverage(now_ms, stale_ms);
        self.stats.committed_reservations = committed.len();
        self.stats.reserved_this_pass = outcome.reserved_this_pass;
        self.stats.in_flight_entries = self.in_flight.entries.len();
        self.stats.in_flight_exits = self.in_flight.exits.len();
        self.stats.in_flight_unwinds = self.in_flight.unwinds.len();
        self.stats.in_flight_margin = self.in_flight.margin;
        self.stats.exits_held = signalled - exits.signals.len();
        self.stats.commands_dropped = self.in_flight.dropped;
        self.evaluated_sequence = snapshot.sequence;

        outcome.newest_update_age_us = self.stats.newest_update_age_us;
        outcome.exits = exits.signals;
        outcome.settling = self.config.shares.map_or_else(Vec::new, |shares| {
            self.unconfirmed
                .assess(snapshot, &exposure.unconfirmed, shares)
        });
        outcome
    }

    pub(crate) fn unsent(&mut self, settling: &Settling) {
        self.unconfirmed.unsent(settling);
    }

    pub(crate) fn note_heartbeat(&mut self) {
        self.stats.heartbeats += 1;
    }

    pub(crate) const fn note_clock(&mut self, clock: SessionClock) {
        self.clock = Some(clock);
    }

    pub(crate) fn read_clock(&mut self) {
        self.note_clock(SessionClock::at((self.wall)()));
    }

    #[cfg(test)]
    pub(crate) fn on_wall(mut self, wall: fn() -> i64) -> Self {
        self.wall = wall;
        self
    }

    pub(crate) fn drain_scope(&self, state: RunState, past_close_by: bool) -> DrainScope {
        let session_ending = matches!(state, RunState::Draining(Drain::EntriesClosed))
            || self
                .clock
                .is_some_and(|clock| clock.minute >= crate::market::session::CLOSE_MINUTE);
        match state {
            RunState::Draining(Drain::Killed) => DrainScope::Everything,
            RunState::Draining(_) if self.config.carry_overnight && session_ending => {
                DrainScope::ExpiringToday
            }
            RunState::Draining(_) => DrainScope::Everything,
            RunState::Running if past_close_by => DrainScope::ExpiringToday,
            RunState::Running | RunState::Stopped => DrainScope::Nothing,
        }
    }

    fn past_close_by(&self) -> bool {
        self.clock
            .is_some_and(|clock| clock.minute >= self.config.close_by_minute)
    }

    pub(crate) fn note_stopped(&mut self, sequence: u64, state: RunState) {
        self.stats.skipped_stopped += 1;
        self.stats.evaluation_us = None;
        self.stats.run_state = state;
        self.evaluated_sequence = sequence;
    }

    pub(crate) fn unwindable(&self) -> Vec<(ResidualBox, [usize; BOX_LEGS])> {
        self.residual
            .iter()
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
                let expires_today = matches!(
                    (self.clock, held.expiry_day),
                    (Some(clock), Some(expiry)) if clock.day == expiry
                );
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
                    expires_today,
                    stock_option: held.stock_option,
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/watcher/scheduler/mod.rs"]
mod tests;
