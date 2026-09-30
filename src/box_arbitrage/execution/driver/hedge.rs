use anyhow::Result;

use super::super::book::Book;
use super::super::journal::Journal;
use super::super::legs::LegRecord;
use super::super::records::BoxPhase;
use super::dispatch::{Working, work};
use super::{Session, entered_with, terms_of};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::request::Kind;

pub(super) fn hedged(legs: &[LegRecord; BOX_LEGS]) -> bool {
    legs.iter()
        .filter(|leg| leg.intent.side == Side::Buy)
        .all(LegRecord::is_filled)
}

pub(super) fn held_back(book: &Book, working: &Working, at: usize) -> bool {
    working.phase == BoxPhase::Entry
        && working.legs[at].side == Side::Sell
        && !book
            .get(&working.intent)
            .is_some_and(|held| hedged(&held.legs))
}

fn unsent_sell(leg: &LegRecord) -> bool {
    leg.intent.side == Side::Sell && leg.dispatched_at_ms.is_none() && leg.remaining_units() > 0
}

pub(crate) fn stage_two_due(book: &Book, identifier: &str) -> bool {
    book.get(identifier)
        .is_some_and(|held| hedged(&held.legs) && held.legs.iter().any(unsent_sell))
}

pub(crate) async fn stage_two(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
    identifier: &str,
    quotes: &[Depth; BOX_LEGS],
) -> Result<()> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    let attempt = held.entry_round;
    let order_type = held.entry.order_type;
    let legs = std::array::from_fn(|at| {
        let leg = &held.legs[at];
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
            phase: BoxPhase::Entry,
            attempt,
            legs,
            buy_first,
            order_type,
            leg_gap,
            kind: Kind::Entry,
            validity,
            product,
            taken: [0; BOX_LEGS],
        },
        quotes,
        session,
    )
    .await
}
