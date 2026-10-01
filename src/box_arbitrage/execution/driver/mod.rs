use anyhow::{Result, bail};

use super::book::Book;
use super::journal::Journal;
use super::orders::{EntryOrder, ExitOrder};
use super::plan::{entry_intent, exit_intent};
use super::records::{BoxPhase, Event, Record};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Quantity};
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::request::check_correlation;

mod advance;
mod dispatch;
mod finish;
mod live;
mod session;
mod unwind;

pub(crate) use advance::{Plan, advance, closing_plan, would_send};
pub(crate) use finish::{abort_entry, finish_entry, finish_exit};
pub(crate) use session::Session;
pub(crate) use unwind::{finish_unwind, unwind};

pub(crate) const MISSED: &str = "missed:";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EntryOutcome {
    Established,
    Aborted { residual: bool },
    Missed,
}

pub(crate) async fn enter(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
    order: &EntryOrder,
) -> Result<(String, Option<EntryOutcome>)> {
    let identifier = session.next_intent();
    let intent = entry_intent(identifier.clone(), session.mode(), order);
    let legs = intent.legs;
    commit(journal, book, Event::EntryIntent(Box::new(intent))).await?;

    advance(
        journal,
        book,
        session,
        (&identifier, BoxPhase::Entry),
        &Plan {
            attempt: 0,
            legs,
            quotes: entry_quotes(order),
            taken: [0; BOX_LEGS],
        },
    )
    .await?;

    let filled = entry_filled(book, &identifier);
    if !filled {
        return Ok((identifier, None));
    }
    let outcome = finish_entry(journal, book, &identifier, order, false).await?;
    Ok((identifier, Some(outcome)))
}

pub(crate) fn entry_quotes(order: &EntryOrder) -> [Depth; BOX_LEGS] {
    std::array::from_fn(|at| order.proposal.legs[at].depth)
}

pub(crate) fn entry_filled(book: &Book, identifier: &str) -> bool {
    book.get(identifier)
        .is_some_and(|held| held.legs.iter().all(super::legs::LegRecord::is_filled))
}

pub(crate) fn working(book: &Book, identifier: &str, phase: BoxPhase) -> bool {
    book.get(identifier).is_some_and(|held| {
        let legs = match phase {
            BoxPhase::Entry => Some(&held.legs),
            BoxPhase::Exit => held.exit.as_ref().map(|attempt| &attempt.legs),
            BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| &attempt.legs),
        };
        legs.is_some_and(|legs| legs.iter().any(super::legs::LegRecord::working))
    })
}

pub(crate) async fn exit(
    journal: &mut Journal,
    book: &mut Book,
    quantity: Quantity,
    order: &ExitOrder,
    session: &mut Session,
) -> Result<Option<bool>> {
    let identifier = order.intent.to_string();
    let attempt = next_attempt(book, &identifier);
    let intent = exit_intent(identifier.clone(), attempt, quantity, order);
    let legs = intent.legs;
    commit(journal, book, Event::ExitIntent(intent)).await?;

    advance(
        journal,
        book,
        session,
        (&identifier, BoxPhase::Exit),
        &Plan {
            attempt,
            legs,
            quotes: order.quotes,
            taken: [0; BOX_LEGS],
        },
    )
    .await?;

    if working(book, &identifier, BoxPhase::Exit) {
        return Ok(None);
    }
    finish_exit(journal, book, &identifier, order)
        .await
        .map(Some)
}

pub(super) fn terms_of(
    book: &Book,
    identifier: &str,
) -> Result<(
    crate::control::profiles::Validity,
    crate::control::profiles::ProductKind,
)> {
    book.get(identifier)
        .map(|held| (held.entry.validity, held.entry.product))
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))
}

pub(super) fn charges_of(
    card: &RateCard,
    legs: impl IntoIterator<Item = (crate::common::depth::Side, Money)>,
) -> Option<Money> {
    legs.into_iter()
        .filter(|(_, turnover)| *turnover > Money::ZERO)
        .try_fold(Money::ZERO, |total, (side, turnover)| {
            total.add(LegCharges::of(card, side, turnover)?.total)
        })
}

fn next_attempt(book: &Book, identifier: &str) -> u32 {
    book.get(identifier)
        .and_then(|held| held.exit.as_ref())
        .map_or(1, |attempt| attempt.intent.attempt + 1)
}

pub(crate) async fn commit(journal: &mut Journal, book: &mut Book, event: Event) -> Result<Record> {
    let label = event.label();
    let intent = event.intent().to_owned();
    if let Event::Dispatched(record) = &event
        && let Err(refusal) = check_correlation(&record.correlation)
    {
        bail!(
            "{} cannot be dispatched: {}",
            record.correlation,
            refusal.describe()
        );
    }
    let at_ms = crate::server::state::now_millis();
    let mut reduced = book.clone();
    if let Err(refusal) = reduced.apply(&journal.preview(at_ms, event.clone())) {
        bail!(
            "the reducer refused {label} for {intent}, so it was not journaled: {}",
            refusal.describe()
        );
    }
    let record = journal.append(at_ms, event).await?;
    *book = reduced;
    Ok(record)
}

#[cfg(test)]
#[path = "../../../../tests/box_arbitrage/execution/driver.rs"]
mod tests;
