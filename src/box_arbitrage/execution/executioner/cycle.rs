use anyhow::Result;

use super::Executioner;
use super::pending::Pending;
use crate::box_arbitrage::execution::driver::{
    Plan, advance, closing_plan, entry_quotes, would_send,
};
use crate::box_arbitrage::execution::legs::LegRecord;
use crate::box_arbitrage::execution::orders::{RetryBasis, RetryOrder};
use crate::box_arbitrage::execution::plan::priced_limit;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::retry::Class;
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::money::Price;
use crate::dhan::feed_packets::Depth;

#[derive(Clone, Debug)]
pub(super) struct Cycle {
    limits: [i64; BOX_LEGS],
    quotes: [Depth; BOX_LEGS],
    retries_at_start: [u32; BOX_LEGS],
    filled_at_start: [u32; BOX_LEGS],
    pub(super) requotes: u32,
    pub(super) finishing: bool,
}

pub(super) enum Step {
    Retry(Box<Plan>),
    Requote,
    Rewind(RewindReason),
    Finish,
}

impl Executioner {
    pub(super) fn cycle_of(&self, intent: &str) -> Option<Cycle> {
        if let Some(cycle) = self.cycles.get(intent) {
            return Some(cycle.clone());
        }
        let Some(Pending::Entry(order)) = self.pending.get(intent) else {
            return None;
        };
        let held = self.book.get(intent)?;
        Some(Cycle {
            limits: std::array::from_fn(|at| held.legs[at].intent.limit_units),
            quotes: entry_quotes(order),
            retries_at_start: [0; BOX_LEGS],
            filled_at_start: [0; BOX_LEGS],
            requotes: 0,
            finishing: false,
        })
    }

    fn plan_at_cycle(
        &self,
        intent: &str,
        attempt: u32,
        wanted: impl Fn(usize, &LegRecord) -> bool,
    ) -> Option<Plan> {
        let cycle = self.cycle_of(intent)?;
        let held = self.book.get(intent)?;
        Some(Plan {
            attempt,
            legs: std::array::from_fn(|at| {
                let record = &held.legs[at];
                let mut leg = record.intent;
                leg.limit_units = cycle.limits[at];
                leg.quantity_units = if wanted(at, record) {
                    record.remaining_units()
                } else {
                    0
                };
                leg
            }),
            quotes: cycle.quotes,
            taken: std::array::from_fn(|at| {
                held.legs[at]
                    .filled_units
                    .saturating_sub(cycle.filled_at_start[at])
            }),
        })
    }

    pub(super) fn progress_plan(&self, intent: &str, phase: BoxPhase) -> Option<Plan> {
        match phase {
            BoxPhase::Entry => self.plan_at_cycle(intent, self.rounds_of(intent), |_, record| {
                record.dispatched_at_ms.is_none()
            }),
            BoxPhase::Exit | BoxPhase::Unwind => {
                let quotes = self.pending.get(intent)?.quotes();
                closing_plan(&self.book, intent, phase, quotes)
            }
        }
    }

    pub(super) fn next_step(&self, intent: &str) -> Step {
        let Some(Pending::Entry(order)) = self.pending.get(intent) else {
            return Step::Finish;
        };
        if self.winding_down(&order.execution) {
            return Step::Finish;
        }
        let (Some(attempts), Some(_)) = (
            order.execution.retry_attempts,
            order.execution.retry_percent,
        ) else {
            return Step::Finish;
        };
        let (Some(held), Some(cycle)) = (self.book.get(intent), self.cycle_of(intent)) else {
            return Step::Finish;
        };
        let short: Vec<usize> = (0..BOX_LEGS)
            .filter(|at| !held.legs[*at].is_filled())
            .collect();
        if short.is_empty()
            || short
                .iter()
                .any(|at| held.legs[*at].ended() && self.class_of(intent, *at) != Class::Retry)
        {
            return Step::Finish;
        }
        let allowed = attempts + u32::from(cycle.requotes > 0);
        let budget_left = |at: usize| {
            held.legs[at]
                .retries
                .saturating_sub(cycle.retries_at_start[at])
                < allowed
        };
        let plan = self.plan_at_cycle(intent, self.rounds_of(intent) + 1, |at, record| {
            !record.is_filled()
                && (record.dispatched_at_ms.is_none() || (record.ended() && budget_left(at)))
        });
        if let Some(plan) = plan
            && would_send(&self.book, (intent, BoxPhase::Entry), &plan)
        {
            return Step::Retry(Box::new(plan));
        }
        let cycle_orders = short.len() * (1 + attempts as usize);
        if self.window_allows(cycle_orders, self.mode_of(intent)) {
            Step::Requote
        } else {
            Step::Rewind(RewindReason::OrderWindow)
        }
    }

    pub(super) async fn retry_round(&mut self, intent: &str, plan: &Plan) -> Result<bool> {
        let wanted = plan
            .legs
            .iter()
            .filter(|leg| leg.quantity_units > 0)
            .count();
        if self.orders_spent(wanted, self.mode_of(intent)) {
            self.rewinding
                .insert(intent.to_owned(), RewindReason::OrderBudget);
            return Ok(false);
        }
        if !self.window_allows(wanted, self.mode_of(intent)) {
            self.rewinding
                .insert(intent.to_owned(), RewindReason::OrderWindow);
            return Ok(false);
        }
        self.stats.retries += 1;
        let sent = advance(
            &mut self.journal,
            &mut self.book,
            &mut self.session,
            (intent, BoxPhase::Entry),
            plan,
        )
        .await?;
        self.collect_endings();
        Ok(sent > 0)
    }

    pub(super) async fn requoted(&mut self, order: &RetryOrder) -> Result<()> {
        let intent = order.intent.as_ref();
        if !self.awaiting.contains(intent) || order.attempt != self.rounds_of(intent) + 1 {
            self.stats.retries_stale += 1;
            return Ok(());
        }
        self.awaiting.remove(intent);
        self.retry_paused.remove(intent);
        if self.wound_down(intent) {
            self.stats.retries_wound_down += 1;
            self.rewinding
                .insert(intent.to_owned(), RewindReason::WoundDown);
            return self.settle(intent).await;
        }
        let Some(cycle) = self.requoted_cycle(order) else {
            self.rewinding
                .insert(intent.to_owned(), RewindReason::RetryUnpriced);
            return self.settle(intent).await;
        };
        self.stats.requotes += 1;
        if cycle.finishing {
            self.stats.requotes_finishing += 1;
        }
        self.cycles.insert(intent.to_owned(), cycle);
        self.settle(intent).await
    }

    fn requoted_cycle(&self, order: &RetryOrder) -> Option<Cycle> {
        let intent = order.intent.as_ref();
        let Some(Pending::Entry(entry)) = self.pending.get(intent) else {
            return None;
        };
        let held = self.book.get(intent)?;
        let previous = self.cycle_of(intent)?;
        let mut limits = previous.limits;
        let mut quotes = previous.quotes;
        for at in 0..BOX_LEGS {
            if held.legs[at].is_filled() {
                continue;
            }
            let fresh = order.legs[at]?;
            let limit = priced_limit(
                fresh.limit,
                held.legs[at].intent.side,
                entry.execution.order_type,
                entry.execution.aggressive_limit_ticks,
                fresh.tick_units,
            )?;
            limits[at] = Price::units(limit);
            quotes[at] = fresh.depth;
        }
        Some(Cycle {
            limits,
            quotes,
            retries_at_start: std::array::from_fn(|at| held.legs[at].retries),
            filled_at_start: std::array::from_fn(|at| held.legs[at].filled_units),
            requotes: previous.requotes + 1,
            finishing: matches!(order.basis, RetryBasis::Finishing { .. }),
        })
    }
}
