use anyhow::Result;

use super::{
    Session, Working, charges_of, commit, entered_with, stage_two, stage_two_due, terms_of, work,
    working,
};
use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::journal::Journal;
use crate::box_arbitrage::execution::orders::UnwindOrder;
use crate::box_arbitrage::execution::plan::escalated;
use crate::box_arbitrage::execution::records::{BoxPhase, Event, LegIntent, UnwindIntent, Unwound};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, net_debit, realised_net};
use crate::common::fees::RateCard;
use crate::common::money::{Money, Price};
use crate::control::profiles::OrderType;
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::request::Kind;

pub(crate) async fn unwind(
    journal: &mut Journal,
    book: &mut Book,
    order: &UnwindOrder,
    session: &mut Session,
) -> Result<Option<bool>> {
    let identifier = order.intent.to_string();
    let attempt = next_unwind_attempt(book, &identifier);
    let (validity, product) = terms_of(book, &identifier)?;
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| {
        let leg = &order.legs[at];
        LegIntent {
            role: leg.role,
            side: leg.side,
            security_id: leg.security_id,
            limit_units: leg
                .limit
                .and_then(|limit| escalated(limit, leg.side, leg.tick_units, attempt))
                .map_or(0, Price::units),
            quantity_units: leg.quantity_units,
            reference_turnover_units: leg.reference_turnover.units(),
        }
    });
    let (buy_first, leg_gap) = entered_with(book, &identifier);
    commit(
        journal,
        book,
        Event::UnwindIntent(UnwindIntent {
            intent: identifier.clone(),
            attempt,
            legs,
            reference_credit_units: order.reference_credit.units(),
        }),
    )
    .await?;

    let quotes: [Depth; BOX_LEGS] = std::array::from_fn(|at| order.legs[at].depth);
    work(
        journal,
        book,
        &Working {
            intent: identifier.clone(),
            phase: BoxPhase::Unwind,
            attempt,
            legs,
            buy_first,
            order_type: OrderType::Limit,
            leg_gap,
            kind: Kind::Exit,
            validity,
            product,
            taken: [0; BOX_LEGS],
        },
        &quotes,
        session,
    )
    .await?;
    if stage_two_due(book, &identifier, BoxPhase::Unwind) {
        stage_two(
            journal,
            book,
            session,
            (&identifier, BoxPhase::Unwind),
            &quotes,
        )
        .await?;
    }

    if working(book, &identifier, BoxPhase::Unwind) {
        return Ok(None);
    }
    finish_unwind(journal, book, &identifier, attempt, &order.card)
        .await
        .map(Some)
}

pub(crate) async fn finish_unwind(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    attempt: u32,
    card: &RateCard,
) -> Result<bool> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} left the book mid-unwind"))?;
    let open = held
        .unwind
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("{identifier} has no unwind attempt"))?;
    let offset: [u32; BOX_LEGS] = std::array::from_fn(|at| open.legs[at].filled_units);
    let credit = net_debit(open.legs.iter().map(|leg| (leg.intent.side, leg.turnover)))
        .and_then(Money::negated)
        .ok_or_else(|| anyhow::anyhow!("the unwind credit overflowed"))?;
    let charges = charges_of(
        card,
        open.legs.iter().map(|leg| (leg.intent.side, leg.turnover)),
    )
    .ok_or_else(|| anyhow::anyhow!("the unwind charges could not be priced"))?;

    let residual: [u32; BOX_LEGS] = std::array::from_fn(|at| {
        held.legs[at]
            .filled_units
            .saturating_sub(held.offset[at] + offset[at])
    });
    let flat = residual.iter().all(|units| *units == 0);
    let realised = if flat {
        let debit = net_debit(held.legs.iter().map(|leg| (leg.intent.side, leg.turnover)))
            .ok_or_else(|| anyhow::anyhow!("the partial entry debit overflowed"))?;
        let total_credit = held
            .unwind_credit
            .add(credit)
            .ok_or_else(|| anyhow::anyhow!("the unwind credit total overflowed"))?;
        let total_charges = held
            .charges_incurred
            .add(held.unwind_charges)
            .and_then(|so_far| so_far.add(charges))
            .ok_or_else(|| anyhow::anyhow!("the incurred charges overflowed"))?;
        Some(
            realised_net(debit, total_credit, total_charges)
                .ok_or_else(|| anyhow::anyhow!("the realised result overflowed"))?
                .units(),
        )
    } else {
        None
    };

    commit(
        journal,
        book,
        Event::Unwound(Unwound {
            intent: identifier.to_owned(),
            attempt,
            offset_units: offset,
            residual_units: residual,
            credit_units: credit.units(),
            charges_units: charges.units(),
            realised_net_units: realised,
        }),
    )
    .await?;
    Ok(flat)
}

fn next_unwind_attempt(book: &Book, identifier: &str) -> u32 {
    book.get(identifier)
        .map_or(1, |held| held.unwind_attempts + 1)
}
