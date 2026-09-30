use anyhow::Result;

use super::Executioner;
use super::pending::Pending;
use crate::box_arbitrage::execution::driver::{RetryPlan, retry};
use crate::box_arbitrage::execution::orders::{RetryOrder, RetryPaused};
use crate::box_arbitrage::execution::plan::priced_limit;
use crate::box_arbitrage::execution::records::{BoxPhase, LegIntent};
use crate::box_arbitrage::execution::retry::{Class, Ending, classify};
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::execution::venue::Placer;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::money::Price;
use crate::control::profiles::ExecutionSettings;
use crate::dhan::orders::reply::Status;
use crate::market::clock;

impl Executioner {
    pub(super) fn collect_endings(&mut self) {
        for (intent, phase, leg, ending) in self.session.drain_endings() {
            if phase == BoxPhase::Entry {
                self.endings.insert((intent, leg), ending);
            }
        }
    }

    pub(super) fn ended(&mut self, intent: &str, leg: usize, ending: Ending) {
        self.endings.insert((intent.to_owned(), leg), ending);
    }

    pub(super) fn rewind_due(&self, intent: &str) -> bool {
        let wound_down = self.wound_down(intent);
        self.book.get(intent).is_some_and(|held| {
            held.legs.iter().enumerate().any(|(at, leg)| {
                leg.ended()
                    && !leg.is_filled()
                    && (wound_down || self.class_of(intent, at) == Class::Rewind)
            })
        })
    }

    pub(super) fn retry_due(&self, intent: &str) -> bool {
        let Some(Pending::Entry(order)) = self.pending.get(intent) else {
            return false;
        };
        let (Some(attempts), Some(_)) = (
            order.execution.retry_attempts,
            order.execution.retry_percent,
        ) else {
            return false;
        };
        if self.rewinding.contains_key(intent)
            || self.rounds_of(intent) >= attempts
            || self.winding_down(&order.execution)
        {
            return false;
        }
        let Some(held) = self.book.get(intent) else {
            return false;
        };
        let mut short = held
            .legs
            .iter()
            .enumerate()
            .filter(|(_, leg)| !leg.is_filled())
            .peekable();
        short.peek().is_some()
            && short.all(|(at, leg)| {
                leg.correlation.is_none() || self.class_of(intent, at) == Class::Retry
            })
    }

    pub(super) async fn confirm_rejections(&mut self, intent: &str) -> Result<()> {
        let Some(Placer::Live(venue)) = self.placer_of_box(intent) else {
            return Ok(());
        };
        let unexplained: Vec<(usize, Ending)> = self
            .endings
            .iter()
            .filter(|((held, _), ending)| {
                held == intent
                    && matches!(
                        ending,
                        Ending::Status {
                            status: Status::Rejected,
                            confirmed: false,
                            ..
                        }
                    )
                    && classify(ending) == Class::ReadFirst
            })
            .map(|((_, leg), ending)| (*leg, ending.clone()))
            .collect();
        for (leg, ending) in unexplained {
            let Ending::Status {
                status,
                code,
                reason,
                requested,
                ..
            } = ending
            else {
                continue;
            };
            let tag = self
                .book
                .get(intent)
                .and_then(|held| held.legs.get(leg))
                .and_then(|record| record.correlation.clone());
            let read = match tag {
                Some(tag) => {
                    self.stats.status_reads += 1;
                    venue.read(tag).await
                }
                None => None,
            };
            if let Some(update) = &read {
                self.apply_update(update).await?;
            }
            self.endings.insert(
                (intent.to_owned(), leg),
                Ending::Status {
                    status,
                    code: read
                        .as_ref()
                        .and_then(|update| update.reason_code.clone())
                        .or(code),
                    reason: read
                        .as_ref()
                        .and_then(|update| update.reason.clone())
                        .or(reason),
                    requested,
                    confirmed: true,
                },
            );
        }
        Ok(())
    }

    fn winding_down(&self, execution: &ExecutionSettings) -> bool {
        let minute = clock::second_of_ist_day((self.now_seconds)()) / 60;
        !self.state().admits_entries() || minute >= execution.close_by_ist_minute
    }

    fn wound_down(&self, intent: &str) -> bool {
        matches!(
            self.pending.get(intent),
            Some(Pending::Entry(order)) if self.winding_down(&order.execution)
        )
    }

    pub(super) fn why_short(&self, intent: &str) -> RewindReason {
        if let Some(ordered) = self.rewinding.get(intent) {
            return *ordered;
        }
        if self.wound_down(intent) {
            return RewindReason::WoundDown;
        }
        if self.rewind_due(intent) {
            return RewindReason::Refused;
        }
        match self.pending.get(intent) {
            Some(Pending::Entry(order)) => match order.execution.retry_attempts {
                Some(allowed) if self.rounds_of(intent) >= allowed => {
                    RewindReason::RetriesSpent { allowed }
                }
                _ => RewindReason::Unfilled,
            },
            _ => RewindReason::Unfilled,
        }
    }

    pub(super) fn rounds_of(&self, intent: &str) -> u32 {
        self.rounds.get(intent).copied().unwrap_or(0)
    }

    fn class_of(&self, intent: &str, leg: usize) -> Class {
        self.endings
            .get(&(intent.to_owned(), leg))
            .map_or(Class::Rewind, classify)
    }

    pub(super) async fn pause_retry(&mut self, paused: &RetryPaused) -> Result<()> {
        let intent = paused.intent.as_ref();
        if !self.awaiting.contains(intent) || paused.attempt != self.rounds_of(intent) + 1 {
            self.stats.retries_stale += 1;
            return Ok(());
        }
        if self.wound_down(intent) {
            self.stats.retries_wound_down += 1;
            self.rewinding
                .insert(intent.to_owned(), RewindReason::WoundDown);
            self.awaiting.remove(intent);
            return self.settle(intent).await;
        }
        self.stats.retries_paused += 1;
        self.retry_paused
            .insert(intent.to_owned(), (paused.attempt, paused.until_ms));
        Ok(())
    }

    pub(super) fn paused_until(&self, intent: &str) -> Option<i64> {
        let (attempt, until_ms) = self.retry_paused.get(intent)?;
        (self.awaiting.contains(intent) && *attempt == self.rounds_of(intent) + 1)
            .then_some(*until_ms)
    }

    pub(super) async fn retry_legs(&mut self, order: &RetryOrder) -> Result<()> {
        let intent = order.intent.as_ref();
        let round = self.rounds_of(intent) + 1;
        if !self.awaiting.contains(intent) || order.attempt != round {
            self.stats.retries_stale += 1;
            return Ok(());
        }
        if self.wound_down(intent) {
            self.stats.retries_wound_down += 1;
            self.rewinding
                .insert(intent.to_owned(), RewindReason::WoundDown);
            self.awaiting.remove(intent);
            return self.settle(intent).await;
        }
        let Some(plan) = self.plan_of(order, round) else {
            self.rewinding
                .insert(intent.to_owned(), RewindReason::RetryUnpriced);
            self.awaiting.remove(intent);
            return self.settle(intent).await;
        };
        let legs = plan
            .legs
            .iter()
            .filter(|leg| leg.quantity_units > 0)
            .count();
        if self.orders_spent(legs, self.mode_of(intent)) {
            self.rewinding
                .insert(intent.to_owned(), RewindReason::OrderBudget);
            self.awaiting.remove(intent);
            return self.settle(intent).await;
        }
        self.awaiting.remove(intent);
        self.rounds.insert(intent.to_owned(), round);
        self.stats.retries += 1;
        retry(
            &mut self.journal,
            &mut self.book,
            &mut self.session,
            intent,
            &plan,
        )
        .await?;
        self.collect_endings();
        self.settle(intent).await
    }

    fn plan_of(&self, order: &RetryOrder, round: u32) -> Option<RetryPlan> {
        let Some(Pending::Entry(entry)) = self.pending.get(order.intent.as_ref()) else {
            return None;
        };
        let held = self.book.get(order.intent.as_ref())?;
        let mut legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| held.legs[at].intent);
        let mut quotes = std::array::from_fn(|_| Default::default());
        for at in 0..BOX_LEGS {
            let remaining = held.legs[at].remaining_units();
            legs[at].quantity_units = remaining;
            if remaining == 0 {
                continue;
            }
            let fresh = order.legs[at]?;
            let limit = priced_limit(
                fresh.limit,
                legs[at].side,
                entry.execution.order_type,
                entry.execution.aggressive_limit_ticks,
                fresh.tick_units,
            )?;
            legs[at].limit_units = Price::units(limit);
            quotes[at] = fresh.depth;
        }
        Some(RetryPlan {
            attempt: round,
            legs,
            quotes,
            taken: std::array::from_fn(|at| held.legs[at].filled_units),
        })
    }
}
