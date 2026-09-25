use anyhow::Result;

use super::Executioner;
use crate::dhan_api::orders::reply::Status;
use crate::dhan_api::orders::updates::{OrderUpdate, Source};
use crate::execution::book::Book;
use crate::execution::driver::commit;
use crate::execution::legs::LegRecord;
use crate::execution::records::{Acknowledged, BoxPhase, Cancelled, Event, Fill, Rejected};
use crate::execution::retry::Ending;

const UNNAMED_REJECTION: &str = "the broker rejected the order without naming a reason";

#[derive(Clone, Debug)]
pub(super) struct Route {
    pub(super) intent: String,
    pub(super) phase: BoxPhase,
    pub(super) leg: usize,
    pub(super) broker_ref: Option<String>,
    pub(super) correlation: Option<String>,
    pub(super) exposed: bool,
    pub(super) filled: bool,
}

impl Executioner {
    pub(super) async fn accept_update(&mut self, update: &OrderUpdate) -> Result<()> {
        if let Some(intent) = self.apply_update(update).await? {
            self.settle(&intent).await?;
        }
        Ok(())
    }

    pub(super) async fn apply_update(&mut self, update: &OrderUpdate) -> Result<Option<String>> {
        self.stats.broker_updates += 1;
        let Some(route) = route_of(&self.book, update) else {
            self.stats.broker_updates_unmatched += 1;
            return Ok(None);
        };
        if let Some(named) = &route.broker_ref
            && named != &update.order_id
        {
            self.conflicting(
                &route,
                format!(
                    "{} names order {} for a leg acknowledged as {named}",
                    update.source.label(),
                    update.order_id
                ),
            );
            return Ok(None);
        }
        let seen = self
            .trails
            .entry(update.order_id.clone())
            .or_default()
            .observe(update);
        if let Some(conflict) = seen.conflict {
            self.conflicting(&route, conflict);
            return Ok(None);
        }
        if !route.exposed {
            if seen.fill.is_some() || seen.ended.is_some() {
                self.conflicting(
                    &route,
                    format!(
                        "the box is resolved, yet {} moved the leg; the book is left for the \
                         operator",
                        update.describe()
                    ),
                );
            }
            return Ok(None);
        }

        if route.broker_ref.is_none() {
            self.record(Event::Acknowledged(Acknowledged {
                intent: route.intent.clone(),
                phase: route.phase,
                leg: route.leg,
                broker_ref: update.order_id.clone(),
            }))
            .await?;
        }
        if let Some(fill) = seen.fill {
            self.record(Event::Fill(Fill {
                intent: route.intent.clone(),
                phase: route.phase,
                leg: route.leg,
                fill_id: fill.fill_id,
                price_units: fill.price_units,
                quantity_units: fill.quantity_units,
            }))
            .await?;
        }
        let filled = route.filled || self.leg_filled(&route);
        if let Some(status) = seen.ended
            && route.phase == BoxPhase::Entry
        {
            let requested = route
                .correlation
                .as_ref()
                .is_some_and(|tag| self.withdrawn.contains(tag));
            self.ended(
                &route.intent,
                route.leg,
                Ending::Status {
                    status,
                    code: update.reason_code.clone(),
                    reason: update.reason.clone(),
                    requested,
                    confirmed: update.source == Source::Read,
                },
            );
        }
        match seen.ended {
            Some(Status::Rejected) => {
                self.record(Event::Rejected(Rejected {
                    intent: route.intent.clone(),
                    phase: route.phase,
                    leg: route.leg,
                    detail: update
                        .reason_text()
                        .unwrap_or_else(|| UNNAMED_REJECTION.to_owned()),
                }))
                .await?;
            }
            Some(Status::Cancelled | Status::Expired) if !filled => {
                self.record(Event::Cancelled(Cancelled {
                    intent: route.intent.clone(),
                    phase: route.phase,
                    leg: route.leg,
                }))
                .await?;
            }
            _ => {}
        }
        Ok(Some(route.intent))
    }

    fn conflicting(&mut self, route: &Route, detail: String) {
        self.stats.broker_conflicts += 1;
        self.faults.push(format!(
            "{} {} leg {}: {detail}; nothing more is derived for it until the order is read back \
             from the broker",
            route.intent,
            route.phase.label(),
            route.leg
        ));
    }

    async fn record(&mut self, event: Event) -> Result<()> {
        commit(&mut self.journal, &mut self.book, event)
            .await
            .map(|_| ())
    }

    fn leg_filled(&self, route: &Route) -> bool {
        self.book
            .get(&route.intent)
            .and_then(|held| legs_of(held, route.phase))
            .and_then(|legs| legs.get(route.leg))
            .is_some_and(LegRecord::is_filled)
    }
}

fn legs_of(held: &crate::execution::boxes::BoxRecord, phase: BoxPhase) -> Option<&[LegRecord]> {
    match phase {
        BoxPhase::Entry => Some(&held.legs),
        BoxPhase::Exit => held.exit.as_ref().map(|attempt| attempt.legs.as_slice()),
        BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| attempt.legs.as_slice()),
    }
}

pub(super) fn route_of(book: &Book, update: &OrderUpdate) -> Option<Route> {
    book.iter().find_map(|held| {
        [BoxPhase::Entry, BoxPhase::Exit, BoxPhase::Unwind]
            .into_iter()
            .find_map(|phase| {
                let legs = legs_of(held, phase)?;
                let leg = legs.iter().position(|leg| names(leg, update))?;
                Some(Route {
                    intent: held.intent().to_owned(),
                    phase,
                    leg,
                    broker_ref: legs[leg].broker_ref.clone(),
                    correlation: legs[leg].correlation.clone(),
                    exposed: held.state.holds_exposure(),
                    filled: legs[leg].is_filled(),
                })
            })
    })
}

fn names(leg: &LegRecord, update: &OrderUpdate) -> bool {
    let by_tag = update
        .correlation
        .as_deref()
        .is_some_and(|tag| leg.correlation.as_deref() == Some(tag));
    by_tag || leg.broker_ref.as_deref() == Some(update.order_id.as_str())
}

#[cfg(test)]
#[path = "../../../tests/execution/executioner/broker.rs"]
mod tests;
