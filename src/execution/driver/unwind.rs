use anyhow::Result;

use super::{Session, Working, charges_of, commit, work};
use crate::control::profiles::OrderType;
use crate::dhan_api::feed_packets::Depth;
use crate::execution::book::Book;
use crate::execution::journal::Journal;
use crate::execution::orders::UnwindOrder;
use crate::execution::records::{BoxPhase, Event, LegIntent, UnwindIntent, Unwound};
use crate::strategy::box_math::{BOX_LEGS, net_debit, realised_net};
use crate::strategy::money::Money;

pub(crate) async fn unwind(
    journal: &mut Journal,
    book: &mut Book,
    order: &UnwindOrder,
    session: &mut Session,
) -> Result<bool> {
    let identifier = order.intent.to_string();
    let attempt = next_unwind_attempt(book, &identifier);
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| LegIntent {
        role: order.legs[at].role,
        side: order.legs[at].side,
        security_id: order.legs[at].security_id,
        limit_units: order.legs[at].limit.units(),
        quantity_units: order.legs[at].quantity_units,
        reference_turnover_units: order.legs[at].reference_turnover.units(),
    });
    let buy_first = book
        .get(&identifier)
        .is_some_and(|held| held.entry.buy_first);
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
            // An unwind is bounded completion of a partial entry at prices the
            // caller computed, not a forced close. It keeps its limit; only a
            // drain exit gives that up.
            order_type: OrderType::Limit,
        },
        &quotes,
        session,
    )
    .await?;

    finish_unwind(journal, book, &identifier, attempt, order).await
}

async fn finish_unwind(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    attempt: u32,
    order: &UnwindOrder,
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
        &order.card,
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
