use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::watch;

use super::config::{SessionClock, WatcherConfig};
use super::evaluator::{AdmissionState, Evaluation, Scratch, evaluate};
use super::monitor::{MonitoredBox, Prequote, locate, monitor_quoted};
use super::pending::{Settling, Unconfirmed};
use super::promotion::Promotions;
pub(crate) use super::stats::WatcherStats;
use super::watchlist::watched_boxes;
use crate::dhan::depth_slots::Capacity;

mod positions;
use crate::box_arbitrage::execution::line::{CommandLine, InFlight};
use crate::box_arbitrage::execution::orders::{Exposure, ResidualBox};
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::margin::admission::MarginRead;
use crate::box_arbitrage::margin::budget::{Budget, Ledger, Ledgers, effective};
use crate::box_arbitrage::margin::funds::FundState;
use crate::box_arbitrage::margin::poll::{Legs, QuotedLegs};
use crate::box_arbitrage::margin::table::MarginTable;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::box_arbitrage::strategy::selector::ScanPlan;
use crate::box_arbitrage::watcher::summaries::Arm;
use crate::common::money::Money;
use crate::control::profiles::MarginSettings;
use crate::control::{Authority, RunState};
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;

pub(crate) const STALE_REFRESHES: i64 = 3;

pub(crate) fn stale_after(refresh_seconds: u32) -> Option<i64> {
    (refresh_seconds > 0).then(|| i64::from(refresh_seconds) * 1_000 * STALE_REFRESHES)
}

pub(crate) fn hold_after(refresh_seconds: u32) -> Option<i64> {
    (refresh_seconds > 0).then(|| i64::from(refresh_seconds) * 1_000)
}

#[derive(Debug)]
pub(crate) struct Watcher {
    config: WatcherConfig,
    scratch: Scratch,
    positions: Vec<MonitoredBox>,
    residual: Vec<(ResidualBox, [usize; BOX_LEGS])>,
    unconfirmed: Unconfirmed,
    margin: watch::Receiver<Arc<MarginTable>>,
    funds: watch::Receiver<Arc<FundState>>,
    authority: watch::Receiver<Authority>,
    exposure: watch::Receiver<Arc<Exposure>>,
    line: CommandLine,
    in_flight: InFlight,
    clock: Option<SessionClock>,
    wall: fn() -> i64,
    committed_margin: Option<Money>,
    margin_settings: MarginSettings,
    budget_since_ms: i64,
    realised_before_today: Option<Ledgers>,
    budget: Budget,
    depth_sockets: watch::Receiver<Capacity>,
    stats: WatcherStats,
    deferred_by_hold: BTreeSet<Arc<str>>,
    quoted: watch::Receiver<Arc<QuotedLegs>>,
    riding: Option<Riding>,
    promotions: Promotions,
}

pub(crate) type Riding = Arc<watch::Sender<Arc<Vec<Legs>>>>;

impl Drop for Watcher {
    fn drop(&mut self) {
        if let Some(riding) = &self.riding {
            riding.send_replace(Arc::new(Vec::new()));
        }
    }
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
            realised_before_today: Some(Ledgers::default()),
            config,
            scratch: Scratch::default(),
            positions: Vec::new(),
            residual: Vec::new(),
            unconfirmed: Unconfirmed::default(),
            margin: watch::channel(Arc::new(MarginTable::default())).1,
            funds: watch::channel(Arc::new(FundState::default())).1,
            depth_sockets: watch::channel(Capacity::default()).1,
            authority,
            exposure,
            line,
            in_flight: InFlight::default(),
            clock: None,
            wall: crate::market::clock::now_seconds,
            committed_margin: None,
            deferred_by_hold: BTreeSet::new(),
            quoted: watch::channel(Arc::new(QuotedLegs::new())).1,
            riding: None,
            promotions: Promotions::default(),
        }
    }

    pub(crate) fn with_quotes(
        mut self,
        quoted: watch::Receiver<Arc<QuotedLegs>>,
        riding: Riding,
    ) -> Self {
        self.quoted = quoted;
        self.riding = Some(riding);
        self
    }

    pub(crate) const fn accumulating(
        mut self,
        since_ms: i64,
        before_today: Option<Ledgers>,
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
        use crate::box_arbitrage::margin::table::{Entry, key_space};

        let keys = key_space(
            snapshot,
            plan,
            &self.config.directions(),
            self.config.product,
        );
        let band = keys.iter().map(|(key, _)| key.clone()).collect();
        let table =
            keys.into_iter()
                .fold(MarginTable::default().banded(band), |table, (key, _)| {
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

    pub(crate) fn with_depth_sockets(mut self, sockets: watch::Receiver<Capacity>) -> Self {
        self.depth_sockets = sockets;
        self
    }

    pub(crate) fn with_funds(mut self, funds: watch::Receiver<Arc<FundState>>) -> Self {
        self.funds = funds;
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

        let exposure = self.exposure.borrow().clone();
        let committed = Arc::clone(&exposure.reservations);
        let counted = Ledger::of_since(&exposure.realised_log, self.budget_since_ms)
            .zip(
                self.realised_before_today
                    .map(|ledgers| ledgers.of(exposure.mode)),
            )
            .and_then(|(today, before)| today.plus(before));
        let uses_ledger = self.margin_settings.increase_with_realised_profit
            || self.margin_settings.decrease_with_realised_loss;
        self.stats.budget_realised = counted;
        let account = self.funds.borrow().account_available(exposure.mode);
        self.budget = match counted {
            Some(counted) => effective(&self.margin_settings, counted, account),
            None if uses_ledger => {
                effective(&self.margin_settings, Ledger::default(), account).without_known_ledger()
            }
            None => effective(&self.margin_settings, Ledger::default(), account),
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
        let past_entries_stop = self.past_entries_stop();
        self.stats.past_entries_stop = past_entries_stop;
        let live_on_touch =
            exposure.mode == Mode::Live && self.config.authorising_arm() == Arm::TouchOnly;
        self.stats.live_needs_depth = live_on_touch;
        let mut outcome = match plan {
            Some(plan) if state.admits_entries() && !past_entries_stop && !live_on_touch => {
                let mut admission = AdmissionState {
                    margin: MarginRead {
                        table: &table,
                        now_ms,
                        stale_ms,
                        lots: self.config.lot_multiplier,
                        pad_percent: self.margin_settings.pad_percent,
                        held: &exposure.margin_held,
                        hold_ms: hold_after(self.margin_settings.refresh_seconds),
                    },
                    committed: &committed,
                    budget: &self.budget,
                    in_flight: &self.in_flight,
                    now_ms,
                    watched_boxes: watched_boxes(self.depth_sockets.borrow_and_update().ceiling),
                };
                evaluate(
                    snapshot,
                    plan,
                    &self.config,
                    &mut self.scratch,
                    &mut admission,
                    &exposure,
                )
            }
            found => {
                if found.is_none() {
                    self.stats.skipped_unconfigured += 1;
                } else if live_on_touch {
                    self.stats.entries_live_on_touch += 1;
                } else if state.admits_entries() {
                    self.stats.entries_after_entry_stop += 1;
                }
                Evaluation {
                    snapshot_sequence: snapshot.sequence,
                    generation: snapshot.generation,
                    ..Evaluation::default()
                }
            }
        };

        let quoted = Arc::clone(&self.quoted.borrow());
        let promoting = self.promote(snapshot, &mut outcome, &quoted, now_ms);
        self.ride(promoting);
        let mut exits = monitor_quoted(
            snapshot,
            &self.positions,
            (&self.config.exit, &self.config.per_unit, &self.config.card),
            self.drain_scope(state, past_close_by),
            self.config
                .prequote_ms
                .or((!self.config.depth_feed).then_some(0))
                .map(|lead_ms| Prequote {
                    quoted: &quoted,
                    lead_ms,
                    hold_ms: self.config.minimum_hold_ms,
                    now_ms,
                    quote_only: !self.config.depth_feed,
                }),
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

        self.stats.exits_waiting_hold = self.hold_back(&mut exits.signals, &exposure, now_ms);
        self.stats.exits_deferred_by_hold = self.deferred_by_hold.len();
        self.stats.minimum_hold_ms = self.config.minimum_hold_ms;
        self.stats.depth_pad_percent = self.config.depth_pad_percent;
        let priced = exits.signals.len();
        exits.signals.retain(|signal| {
            signal.forced
                || !exposure.refutes(
                    signal.security_ids,
                    signal.basis.position.direction,
                    signal.basis.generation,
                    signal.basis.book_revisions,
                    now_ms,
                )
        });
        self.stats.exits_refuted = priced - exits.signals.len();
        let signalled = exits.signals.len();
        exits
            .signals
            .retain(|signal| !self.in_flight.holds_exit(&signal.intent));

        self.stats.evaluations += 1;
        self.stats.last_scan_us = elapsed_us(since).saturating_sub(started_us);
        self.stats.evaluation_us = Some(self.stats.last_scan_us);
        self.stats.proposals = outcome.proposals.len();
        self.stats.touch = outcome.touch;
        self.stats.depth = outcome.depth;
        self.stats.monitor = exits.counts;
        self.stats.admission = outcome.admission;
        self.stats.duplication = outcome.duplication;
        self.stats.margin = table.coverage(now_ms, stale_ms);
        self.stats.reserved_this_pass = outcome.reserved_this_pass;
        self.stats.in_flight_entries = self.in_flight.entries.len();
        self.stats.in_flight_exits = self.in_flight.exits.len();
        self.stats.in_flight_unwinds = self.in_flight.unwinds.len();
        self.stats.in_flight_margin = self.in_flight.margin;
        self.stats.exits_held = signalled - exits.signals.len();
        self.stats.commands_dropped = self.in_flight.dropped;

        outcome.exits = exits.signals;
        outcome.marks = exits.marks;
        outcome.settling = self.config.shares.map_or_else(Vec::new, |shares| {
            self.unconfirmed
                .assess(snapshot, &exposure.unconfirmed, shares, now_ms)
        });
        outcome
    }

    pub(crate) fn unsent(&mut self, settling: &Settling) {
        self.unconfirmed.unsent(settling);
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

    pub(crate) fn note_stopped(&mut self, state: RunState) {
        self.stats.evaluation_us = None;
        self.stats.run_state = state;
    }
}

#[cfg(test)]
#[path = "../../../../tests/box_arbitrage/watcher/scheduler/mod.rs"]
mod tests;
