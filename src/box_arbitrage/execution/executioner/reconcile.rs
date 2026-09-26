use anyhow::Result;

use super::Executioner;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::driver::{finish_unwind, working};
use crate::box_arbitrage::execution::records::{BoxPhase, Mode};
use crate::box_arbitrage::execution::venue::Placer;
use crate::common::fees::RateCard;

impl Executioner {
    pub(crate) async fn reconcile(&mut self, card: Option<RateCard>) -> Result<Vec<String>> {
        let live: Vec<(String, BoxPhase)> = self
            .book
            .iter()
            .filter(|held| held.entry.mode == Mode::Live)
            .filter_map(|held| phase_of(held.state).map(|phase| (held.intent().to_owned(), phase)))
            .collect();
        let mut unresolved = Vec::new();
        for (intent, phase) in live {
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
            if working(&self.book, &intent, phase) {
                unresolved.push(format!(
                    "{intent}: a {} leg is still working or unread at Dhan after the restart",
                    phase.label()
                ));
                continue;
            }
            match (phase, card) {
                (BoxPhase::Unwind, Some(card)) => {
                    let attempt = self
                        .book
                        .get(&intent)
                        .and_then(|held| held.unwind.as_ref())
                        .map_or(0, |open| open.intent.attempt);
                    if finish_unwind(&mut self.journal, &mut self.book, &intent, attempt, &card)
                        .await?
                    {
                        self.stats.unwinds_flattened += 1;
                    }
                }
                _ => unresolved.push(format!(
                    "{intent}: every {} leg is read back and final at Dhan; the order that \
                     finishes it did not survive the restart, so it is the operator's to resolve",
                    phase.label()
                )),
            }
        }
        self.publish();
        Ok(unresolved)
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
