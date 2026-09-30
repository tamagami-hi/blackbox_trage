use anyhow::Result;

use super::super::book::Book;
use super::super::boxes::BoxRecord;
use super::super::journal::Journal;
use super::super::legs::LegRecord;
use super::super::records::BoxPhase;
use super::dispatch::{Working, work};
use super::{Session, entered_with, terms_of};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::control::profiles::OrderType;
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::request::Kind;

pub(super) fn hedged(legs: &[LegRecord; BOX_LEGS]) -> bool {
    legs.iter()
        .filter(|leg| leg.intent.side == Side::Buy)
        .all(LegRecord::is_filled)
}

fn legs_of(held: &BoxRecord, phase: BoxPhase) -> Option<&[LegRecord; BOX_LEGS]> {
    match phase {
        BoxPhase::Entry => Some(&held.legs),
        BoxPhase::Exit => held.exit.as_ref().map(|attempt| &attempt.legs),
        BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| &attempt.legs),
    }
}

pub(super) fn held_back(book: &Book, working: &Working, at: usize) -> bool {
    working.legs[at].side == Side::Sell
        && !book
            .get(&working.intent)
            .and_then(|held| legs_of(held, working.phase))
            .is_some_and(hedged)
}

fn unsent_sell(leg: &LegRecord) -> bool {
    leg.intent.side == Side::Sell && leg.dispatched_at_ms.is_none() && leg.remaining_units() > 0
}

pub(crate) fn stage_two_due(book: &Book, identifier: &str, phase: BoxPhase) -> bool {
    book.get(identifier)
        .and_then(|held| legs_of(held, phase))
        .is_some_and(|legs| hedged(legs) && legs.iter().any(unsent_sell))
}

fn stage_of(held: &BoxRecord, phase: BoxPhase) -> Option<(u32, OrderType, Kind)> {
    match phase {
        BoxPhase::Entry => Some((held.entry_round, held.entry.order_type, Kind::Entry)),
        BoxPhase::Exit => held.exit.as_ref().map(|attempt| {
            (
                attempt.intent.attempt,
                attempt.intent.order_type,
                Kind::for_exit(attempt.intent.reason),
            )
        }),
        BoxPhase::Unwind => held
            .unwind
            .as_ref()
            .map(|attempt| (attempt.intent.attempt, OrderType::Limit, Kind::Exit)),
    }
}

pub(crate) async fn stage_two(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
    (identifier, phase): (&str, BoxPhase),
    quotes: &[Depth; BOX_LEGS],
) -> Result<()> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    let (Some(attempted), Some((attempt, order_type, kind))) =
        (legs_of(held, phase), stage_of(held, phase))
    else {
        return Ok(());
    };
    let legs = std::array::from_fn(|at| {
        let leg = &attempted[at];
        let mut intent = leg.intent;
        intent.quantity_units = if unsent_sell(leg) {
            leg.remaining_units()
        } else {
            0
        };
        intent
    });
    let (buy_first, leg_gap) = entered_with(book, identifier);
    let (validity, product) = terms_of(book, identifier)?;
    work(
        journal,
        book,
        &Working {
            intent: identifier.to_owned(),
            phase,
            attempt,
            legs,
            buy_first,
            order_type,
            leg_gap,
            kind,
            validity,
            product,
            taken: [0; BOX_LEGS],
        },
        quotes,
        session,
    )
    .await
}
