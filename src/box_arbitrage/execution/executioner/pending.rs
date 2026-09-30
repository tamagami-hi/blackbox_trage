use anyhow::Result;

use super::Executioner;
use crate::box_arbitrage::execution::driver::{
    EntryOutcome, abort_entry, entry_filled, finish_entry, finish_exit, finish_unwind, stage_two,
    stage_two_due, working,
};
use crate::box_arbitrage::execution::orders::{EntryOrder, ExitOrder, Refutation, UnwindOrder};
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::execution::venue::Placer;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::dhan::orders::desk::Withdrawal;

#[derive(Clone, Debug)]
pub(super) enum Pending {
    Entry(Box<EntryOrder>),
    Exit(Box<ExitOrder>),
    Unwind(Box<UnwindOrder>),
}

impl Pending {
    fn quotes(&self) -> [crate::dhan::feed_packets::Depth; BOX_LEGS] {
        match self {
            Self::Entry(order) => std::array::from_fn(|at| order.proposal.legs[at].depth),
            Self::Exit(order) => order.quotes,
            Self::Unwind(order) => std::array::from_fn(|at| order.legs[at].depth),
        }
    }

    pub(super) const fn phase(&self) -> BoxPhase {
        match self {
            Self::Entry(_) => BoxPhase::Entry,
            Self::Exit(_) => BoxPhase::Exit,
            Self::Unwind(_) => BoxPhase::Unwind,
        }
    }
}

impl Executioner {
    pub(super) async fn settle(&mut self, intent: &str) -> Result<()> {
        let Some(phase) = self.pending.get(intent).map(Pending::phase) else {
            return Ok(());
        };
        if phase == BoxPhase::Entry {
            self.confirm_rejections(intent).await?;
        }
        if phase == BoxPhase::Entry
            && (self.rewind_due(intent) || self.rewinding.contains_key(intent))
        {
            self.withdraw(intent, phase).await?;
        }
        if !(phase == BoxPhase::Entry && self.rewinding.contains_key(intent))
            && stage_two_due(&self.book, intent, phase)
        {
            let quotes = self.pending.get(intent).map_or_else(
                || std::array::from_fn(|_| Default::default()),
                Pending::quotes,
            );
            stage_two(
                &mut self.journal,
                &mut self.book,
                &mut self.session,
                (intent, phase),
                &quotes,
            )
            .await?;
            self.collect_endings();
        }
        if working(&self.book, intent, phase) {
            return Ok(());
        }
        if phase == BoxPhase::Entry && self.retry_due(intent) {
            self.awaiting.insert(intent.to_owned());
            return Ok(());
        }
        let short = self.why_short(intent);
        let Some(pending) = self.pending.remove(intent) else {
            return Ok(());
        };
        self.rewinding.remove(intent);
        self.awaiting.remove(intent);
        self.retry_paused.remove(intent);
        self.rounds.remove(intent);
        match pending {
            Pending::Entry(order) => {
                let outcome = if entry_filled(&self.book, intent) {
                    finish_entry(&mut self.journal, &mut self.book, intent, &order).await?
                } else {
                    abort_entry(
                        &mut self.journal,
                        &mut self.book,
                        intent,
                        &order.card,
                        short.detail(),
                    )
                    .await?
                };
                self.entered(intent, &order, outcome);
            }
            Pending::Exit(order) => {
                if finish_exit(&mut self.journal, &mut self.book, intent, &order).await? {
                    self.stats.exits_settled += 1;
                } else {
                    self.unfinished(&order).await?;
                }
            }
            Pending::Unwind(order) => {
                let attempt = self
                    .book
                    .get(intent)
                    .and_then(|held| held.unwind.as_ref())
                    .map_or(0, |open| open.intent.attempt);
                if finish_unwind(
                    &mut self.journal,
                    &mut self.book,
                    intent,
                    attempt,
                    &order.card,
                )
                .await?
                {
                    self.stats.unwinds_flattened += 1;
                    self.requested.remove(intent);
                }
            }
        }
        Ok(())
    }

    pub(super) fn entered(&mut self, intent: &str, order: &EntryOrder, outcome: EntryOutcome) {
        match outcome {
            EntryOutcome::Established => {
                self.stats.entries_established += 1;
                if let Some(tick_at) = order.tick_at {
                    self.session.note_established(tick_at);
                }
            }
            EntryOutcome::Aborted { .. } => {
                self.stats.entries_aborted += 1;
                self.refute_unfilled(intent, order);
            }
            EntryOutcome::Missed => self.stats.entries_missed += 1,
        }
    }

    fn refute_unfilled(&mut self, intent: &str, order: &EntryOrder) {
        let Some(held) = self.book.get(intent) else {
            return;
        };
        let quantity = order.proposal.quantity.units();
        let stale: [Option<u64>; BOX_LEGS] = std::array::from_fn(|at| {
            (held.legs[at].filled_units < quantity).then_some(order.quoting.book_revisions[at])
        });
        if stale.iter().all(Option::is_none) {
            return;
        }
        self.refute(Refutation {
            security_ids: order.proposal.identity.security_ids,
            direction: order.proposal.direction,
            generation: order.quoting.generation,
            stale,
            until_ms: None,
        });
    }

    pub(super) async fn verify(&mut self, intent: &str) -> Result<()> {
        let Some(Placer::Live(venue)) = self.placer_of_box(intent) else {
            return Ok(());
        };
        let Some(phase) = self.pending.get(intent).map(Pending::phase) else {
            return Ok(());
        };
        self.stats.status_reads += 1;
        for (tag, _) in self.working_orders(intent, phase) {
            self.read_back(venue.as_ref(), intent, tag).await?;
        }
        self.settle(intent).await
    }

    pub(super) async fn rewind(&mut self, intent: &str, reason: RewindReason) -> Result<()> {
        let Some(phase) = self.pending.get(intent).map(Pending::phase) else {
            return Ok(());
        };
        if phase == BoxPhase::Entry && !self.rewinding.contains_key(intent) {
            self.rewinding.insert(intent.to_owned(), reason);
            self.stats.rewinds += 1;
            if reason.fail_safe() {
                self.stats.rewinds_fail_safe += 1;
            }
        }
        self.settle(intent).await
    }

    pub(super) fn working_orders(
        &self,
        intent: &str,
        phase: BoxPhase,
    ) -> Vec<(String, Option<String>)> {
        let Some(held) = self.book.get(intent) else {
            return Vec::new();
        };
        let legs = match phase {
            BoxPhase::Entry => Some(&held.legs),
            BoxPhase::Exit => held.exit.as_ref().map(|attempt| &attempt.legs),
            BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| &attempt.legs),
        };
        legs.into_iter()
            .flatten()
            .filter(|leg| leg.working())
            .filter_map(|leg| Some((leg.correlation.clone()?, leg.broker_ref.clone())))
            .collect()
    }

    pub(super) async fn read_back(
        &mut self,
        venue: &dyn crate::box_arbitrage::execution::venue::Venue,
        intent: &str,
        tag: String,
    ) -> Result<()> {
        match venue.read(tag.clone()).await {
            Some(update) => {
                self.apply_update(&update).await?;
            }
            None => self.faults.push(format!(
                "{intent}: {tag} could not be read back, so it stays unknown"
            )),
        }
        Ok(())
    }

    pub(super) fn mode_of(&self, intent: &str) -> crate::box_arbitrage::execution::records::Mode {
        self.book.get(intent).map_or(
            crate::box_arbitrage::execution::records::Mode::Live,
            |held| held.entry.mode,
        )
    }

    pub(super) fn placer_of_box(&self, intent: &str) -> Option<Placer> {
        let mode = self.book.get(intent)?.entry.mode;
        self.session.placer_of(mode)
    }

    pub(super) async fn withdraw(&mut self, intent: &str, phase: BoxPhase) -> Result<()> {
        let Some(Placer::Live(venue)) = self.placer_of_box(intent) else {
            return Ok(());
        };
        let open: Vec<(String, Option<String>)> = self
            .working_orders(intent, phase)
            .into_iter()
            .filter(|(tag, _)| !self.withdrawn.contains(tag))
            .collect();
        for (tag, broker_ref) in open {
            self.withdrawn.insert(tag.clone());
            if let Some(broker_ref) = broker_ref {
                match venue.cancel(broker_ref).await {
                    Withdrawal::Cancelled { .. } => {}
                    Withdrawal::Refused(detail) | Withdrawal::Unknown(detail) => {
                        self.faults.push(format!(
                            "{intent}: the cancel of {tag} was not confirmed: {detail}"
                        ));
                    }
                }
            }
            self.read_back(venue.as_ref(), intent, tag).await?;
        }
        Ok(())
    }
}
