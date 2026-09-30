use anyhow::Result;

use super::Executioner;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::driver::{abort_entry, finish_unwind, working};
use crate::box_arbitrage::execution::records::{BoxPhase, Mode};
use crate::box_arbitrage::execution::venue::Placer;
use crate::common::fees::RateCard;

pub(crate) const REWOUND_AFTER_RESTART: &str = "the engine restarted before this entry finished, \
     and the order that allows its retry did not survive, so the entry is rewound";

impl Executioner {
    pub(crate) async fn reconcile(&mut self, card: Option<RateCard>) -> Result<Vec<String>> {
        let unfinished: Vec<(String, Mode, BoxPhase)> = self
            .book
            .iter()
            .filter_map(|held| {
                let phase = phase_of(held.state)?;
                let mode = held.entry.mode;
                (mode == Mode::Live || phase == BoxPhase::Entry)
                    .then(|| (held.intent().to_owned(), mode, phase))
            })
            .collect();
        let mut unresolved = Vec::new();
        for (intent, mode, phase) in unfinished {
            if mode == Mode::Live {
                let Some(Placer::Live(venue)) = self.placer_of_box(&intent) else {
                    unresolved.push(format!(
                        "{intent} opened live and no broker venue is attached to read it back"
                    ));
                    continue;
                };
                for (tag, _) in self.working_orders(&intent, phase) {
                    self.stats.status_reads += 1;
                    self.read_back(venue.as_ref(), &intent, tag).await?;
                }
                if phase == BoxPhase::Entry {
                    self.withdraw(&intent, phase).await?;
                }
            }
            if working(&self.book, &intent, phase) {
                unresolved.push(format!(
                    "{intent}: a {} leg is still working or unread at Dhan after the restart",
                    phase.label()
                ));
                continue;
            }
            if let Some(detail) = self.resolve(&intent, phase, card).await? {
                unresolved.push(detail);
            }
        }
        self.publish();
        Ok(unresolved)
    }

    async fn resolve(
        &mut self,
        intent: &str,
        phase: BoxPhase,
        card: Option<RateCard>,
    ) -> Result<Option<String>> {
        let Some(card) = card else {
            return Ok(Some(format!(
                "{intent}: every {} leg is final, and no profile is applied to price its \
                 charges, so it is the operator's to resolve",
                phase.label()
            )));
        };
        match phase {
            BoxPhase::Unwind => {
                let attempt = self
                    .book
                    .get(intent)
                    .and_then(|held| held.unwind.as_ref())
                    .map_or(0, |open| open.intent.attempt);
                if finish_unwind(&mut self.journal, &mut self.book, intent, attempt, &card).await? {
                    self.stats.unwinds_flattened += 1;
                }
                Ok(None)
            }
            BoxPhase::Entry if self.complete(intent) => Ok(Some(format!(
                "{intent}: every entry leg filled, and the order that would establish it did \
                 not survive the restart, so it is the operator's to resolve"
            ))),
            BoxPhase::Entry => {
                abort_entry(
                    &mut self.journal,
                    &mut self.book,
                    intent,
                    &card,
                    REWOUND_AFTER_RESTART.to_owned(),
                )
                .await?;
                self.stats.rewinds += 1;
                self.stats.entries_aborted += 1;
                Ok(None)
            }
            BoxPhase::Exit => Ok(Some(format!(
                "{intent}: every exit leg is read back and final at Dhan; the order that \
                 finishes it did not survive the restart, so it is the operator's to resolve"
            ))),
        }
    }

    fn complete(&self, intent: &str) -> bool {
        self.book.get(intent).is_some_and(|held| {
            held.legs
                .iter()
                .all(|leg| leg.filled_units == leg.intent.quantity_units)
        })
    }
}

const fn phase_of(state: BoxState) -> Option<BoxPhase> {
    match state {
        BoxState::Establishing => Some(BoxPhase::Entry),
        BoxState::Closing => Some(BoxPhase::Exit),
        BoxState::Unwinding => Some(BoxPhase::Unwind),
        BoxState::Open
        | BoxState::Closed
        | BoxState::Aborted
        | BoxState::Unwound
        | BoxState::NeedsIntervention => None,
    }
}
