use anyhow::Result;

use super::Executioner;
use super::pending::Pending;
use crate::box_arbitrage::execution::orders::RetryPaused;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::retry::{Class, Ending, classify};
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::execution::venue::Placer;
use crate::control::profiles::ExecutionSettings;
use crate::dhan::orders::reply::Status;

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

    pub(super) fn winding_down(&self, execution: &ExecutionSettings) -> bool {
        let minute = crate::market::session::session_minute((self.now_seconds)());
        !self.state().admits_entries() || minute >= execution.close_by_ist_minute
    }

    pub(super) fn wound_down(&self, intent: &str) -> bool {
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
        let requotes = self.cycles.get(intent).map_or(0, |cycle| cycle.requotes);
        match self.pending.get(intent) {
            Some(Pending::Entry(_)) if requotes > 0 => RewindReason::RequotesSpent { requotes },
            Some(Pending::Entry(order)) => match order.execution.retry_attempts {
                Some(allowed) if self.retried(intent) => RewindReason::RetriesSpent { allowed },
                _ => RewindReason::Unfilled,
            },
            _ => RewindReason::Unfilled,
        }
    }

    fn retried(&self, intent: &str) -> bool {
        self.book
            .get(intent)
            .is_some_and(|held| held.legs.iter().any(|leg| !leg.is_filled() && leg.ended()))
    }

    pub(super) fn rounds_of(&self, intent: &str) -> u32 {
        self.book.get(intent).map_or(0, |held| held.entry_round)
    }

    pub(super) fn class_of(&self, intent: &str, leg: usize) -> Class {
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
}
