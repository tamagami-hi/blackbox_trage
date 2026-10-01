use std::sync::Arc;

use super::Watcher;
use crate::box_arbitrage::execution::orders::Command;
use crate::box_arbitrage::execution::orders::{Exposure, ResidualBox};
use crate::box_arbitrage::margin::poll::{Legs, QuotedLegs};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::box_arbitrage::watcher::evaluator::Evaluation;
use crate::box_arbitrage::watcher::monitor::{DrainScope, ExitSignal, MonitoredBox, locate};
use crate::box_arbitrage::watcher::promotion::{PromotionCounts, Sieve};
use crate::control::RunState;
use crate::control::authority::Drain;
use crate::market_data::snapshot::EvaluationSnapshot;

impl Watcher {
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
            RunState::Running if past_close_by && self.config.carry_overnight => {
                DrainScope::ExpiringToday
            }
            RunState::Running if past_close_by => DrainScope::Everything,
            RunState::Running | RunState::Stopped => DrainScope::Nothing,
        }
    }

    pub(super) fn past_close_by(&self) -> bool {
        self.clock
            .is_some_and(|clock| clock.minute >= self.config.close_by_minute)
    }

    pub(super) fn past_entries_stop(&self) -> bool {
        self.clock
            .is_some_and(|clock| clock.minute >= self.config.entries_stop_minute)
    }

    pub(crate) fn unwindable(&self) -> Vec<(ResidualBox, [usize; BOX_LEGS])> {
        self.residual
            .iter()
            .filter(|(residual, _)| !self.in_flight.holds_unwind(&residual.intent))
            .cloned()
            .collect()
    }

    pub(super) fn resolve_positions(&mut self, snapshot: &EvaluationSnapshot, exposure: &Exposure) {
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
                    mode: held.mode,
                    opened_at_ms: held.opened_at_ms,
                    requested: exposure.exit_requested.contains(&held.intent),
                });
            }
        }
    }

    pub(super) fn promote(
        &mut self,
        snapshot: &EvaluationSnapshot,
        outcome: &mut Evaluation,
        quoted: &QuotedLegs,
        now_ms: i64,
    ) -> Vec<Legs> {
        if !self.config.depth_feed {
            outcome.watch.clear();
            self.stats.promotions = PromotionCounts::default();
            return Vec::new();
        }
        if !self.config.quote_before_depth {
            self.stats.promotions = PromotionCounts::default();
            return Vec::new();
        }
        let sieve = Sieve {
            snapshot,
            quoted,
            card: &self.config.card,
            near_percent: self.config.near.map(|near| near.percent),
            now_ms,
        };
        let sifted = self
            .promotions
            .sift(std::mem::take(&mut outcome.watch), &sieve);
        outcome.watch = sifted.promoted;
        for refused in sifted.refusals {
            self.line.send(Command::QuoteRefused(Box::new(refused)));
        }
        self.stats.promotions = sifted.counts;
        sifted.asked
    }

    pub(super) fn ride(&self, promoting: Vec<Legs>) {
        let Some(riding) = &self.riding else {
            return;
        };
        let open = self
            .positions
            .iter()
            .filter(|_| self.config.prequote_ms.is_some() || !self.config.depth_feed)
            .map(|held| held.security_ids);
        let wanted: Vec<Legs> = open.chain(promoting).collect();
        riding.send_if_modified(|current| {
            if current.as_slice() == wanted.as_slice() {
                return false;
            }
            *current = Arc::new(wanted);
            true
        });
    }

    pub(super) fn hold_back(
        &mut self,
        signals: &mut Vec<ExitSignal>,
        exposure: &Exposure,
        now_ms: i64,
    ) -> usize {
        let minimum = self.config.minimum_hold_ms;
        let before = signals.len();
        signals.retain(|signal| {
            if signal.forced {
                return true;
            }
            let held_for = exposure
                .positions
                .iter()
                .find(|held| held.intent == signal.intent)
                .map(|held| now_ms.saturating_sub(held.opened_at_ms));
            let waiting = held_for.is_none_or(|held_for| held_for < minimum);
            if waiting {
                self.deferred_by_hold.insert(Arc::clone(&signal.intent));
            }
            !waiting
        });
        before - signals.len()
    }
}
