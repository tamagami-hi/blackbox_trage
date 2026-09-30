use std::time::Duration;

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
use crate::dhan::orders::request::Kind;
use crate::dhan::orders::request::check_correlation;

mod dispatch;
mod finish;
mod hedge;
mod live;
mod session;
mod unwind;

use dispatch::{Working, work};
pub(crate) use finish::{abort_entry, finish_entry, finish_exit};
pub(crate) use hedge::{stage_two, stage_two_due};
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
    let validity = intent.validity;
    let product = intent.product;
    let legs = intent.legs;
    let buy_first = intent.buy_first;
    let order_type = intent.order_type;
    let leg_gap = Duration::from_millis(intent.leg_gap_ms);
    commit(journal, book, Event::EntryIntent(Box::new(intent))).await?;

    let quotes: [Depth; BOX_LEGS] = std::array::from_fn(|at| order.proposal.legs[at].depth);
    work(
        journal,
        book,
        &Working {
            intent: identifier.clone(),
            phase: BoxPhase::Entry,
            attempt: 0,
            legs,
            buy_first,
            order_type,
            leg_gap,
            kind: Kind::Entry,
            validity,
            product,
            taken: [0; BOX_LEGS],
        },
        &quotes,
        session,
    )
    .await?;
    if stage_two_due(book, &identifier, BoxPhase::Entry) {
        stage_two(
            journal,
            book,
            session,
            (&identifier, BoxPhase::Entry),
            &quotes,
        )
        .await?;
    }

    let filled = entry_filled(book, &identifier);
    if !filled {
        return Ok((identifier, None));
    }
    let outcome = finish_entry(journal, book, &identifier, order).await?;
    Ok((identifier, Some(outcome)))
}

pub(crate) fn entry_filled(book: &Book, identifier: &str) -> bool {
    book.get(identifier)
        .is_some_and(|held| held.legs.iter().all(super::legs::LegRecord::is_filled))
}

#[derive(Clone, Debug)]
pub(crate) struct RetryPlan {
    pub(crate) attempt: u32,
    pub(crate) legs: [super::records::LegIntent; BOX_LEGS],
    pub(crate) quotes: [Depth; BOX_LEGS],
    pub(crate) taken: [u32; BOX_LEGS],
}

pub(crate) async fn retry(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
    identifier: &str,
    plan: &RetryPlan,
) -> Result<()> {
    let (buy_first, leg_gap) = entered_with(book, identifier);
    let (validity, product) = terms_of(book, identifier)?;
    let order_type = book
        .get(identifier)
        .map(|held| held.entry.order_type)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    work(
        journal,
        book,
        &Working {
            intent: identifier.to_owned(),
            phase: BoxPhase::Entry,
            attempt: plan.attempt,
            legs: plan.legs,
            buy_first,
            order_type,
            leg_gap,
            kind: Kind::Entry,
            validity,
            product,
            taken: plan.taken,
        },
        &plan.quotes,
        session,
    )
    .await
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
    let order_type = intent.order_type;
    let (buy_first, leg_gap) = entered_with(book, &identifier);
    let (validity, product) = terms_of(book, &identifier)?;
    commit(journal, book, Event::ExitIntent(intent)).await?;

    work(
        journal,
        book,
        &Working {
            intent: identifier.clone(),
            phase: BoxPhase::Exit,
            attempt,
            legs,
            buy_first,
            order_type,
            leg_gap,
            kind: Kind::for_exit(order.reason),
            validity,
            product,
            taken: [0; BOX_LEGS],
        },
        &order.quotes,
        session,
    )
    .await?;
    if stage_two_due(book, &identifier, BoxPhase::Exit) {
        stage_two(
            journal,
            book,
            session,
            (&identifier, BoxPhase::Exit),
            &order.quotes,
        )
        .await?;
    }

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

fn entered_with(book: &Book, identifier: &str) -> (bool, Duration) {
    book.get(identifier)
        .map_or((false, Duration::ZERO), |held| {
            (
                held.entry.buy_first,
                Duration::from_millis(held.entry.leg_gap_ms),
            )
        })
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
