use anyhow::Result;

use super::Executioner;
use crate::dhan_api::orders::desk::Withdrawal;
use crate::execution::driver::{EntryOutcome, finish_entry, finish_exit, finish_unwind, working};
use crate::execution::orders::{EntryOrder, ExitOrder, UnwindOrder};
use crate::execution::records::BoxPhase;
use crate::execution::venue::Placer;

#[derive(Clone, Debug)]
pub(super) enum Pending {
    Entry(Box<EntryOrder>),
    Exit(Box<ExitOrder>),
    Unwind(Box<UnwindOrder>),
}

impl Pending {
    const fn phase(&self) -> BoxPhase {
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
        if phase == BoxPhase::Entry && self.refused(intent) {
            self.withdraw(intent, phase).await?;
        }
        if working(&self.book, intent, phase) {
            return Ok(());
        }
        let Some(pending) = self.pending.remove(intent) else {
            return Ok(());
        };
        match pending {
            Pending::Entry(order) => {
                let outcome =
                    finish_entry(&mut self.journal, &mut self.book, intent, &order).await?;
                self.entered(&order, outcome);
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
                if finish_unwind(&mut self.journal, &mut self.book, intent, attempt, &order).await?
                {
                    self.stats.unwinds_flattened += 1;
                    self.requested.remove(intent);
                }
            }
        }
        Ok(())
    }

    pub(super) fn entered(&mut self, order: &EntryOrder, outcome: EntryOutcome) {
        match outcome {
            EntryOutcome::Established => {
                self.stats.entries_established += 1;
                if let Some(tick_at) = order.tick_at {
                    self.session.note_established(tick_at);
                }
            }
            EntryOutcome::Aborted { .. } => self.stats.entries_aborted += 1,
        }
    }

    fn refused(&self, intent: &str) -> bool {
        self.book
            .get(intent)
            .is_some_and(|held| held.legs.iter().any(|leg| leg.rejection.is_some()))
    }

    pub(super) async fn withdraw(&mut self, intent: &str, phase: BoxPhase) -> Result<()> {
        let Placer::Live(venue) = self.session.placer.clone() else {
            return Ok(());
        };
        let Some(held) = self.book.get(intent) else {
            return Ok(());
        };
        let legs = match phase {
            BoxPhase::Entry => Some(&held.legs),
            BoxPhase::Exit => held.exit.as_ref().map(|attempt| &attempt.legs),
            BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| &attempt.legs),
        };
        let open: Vec<(String, Option<String>)> = legs
            .into_iter()
            .flatten()
            .filter(|leg| leg.working())
            .filter_map(|leg| Some((leg.correlation.clone()?, leg.broker_ref.clone())))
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
            match venue.read(tag.clone()).await {
                Some(update) => {
                    self.apply_update(&update).await?;
                }
                None => self.faults.push(format!(
                    "{intent}: {tag} could not be read back, so it stays unknown"
                )),
            }
        }
        Ok(())
    }
}
