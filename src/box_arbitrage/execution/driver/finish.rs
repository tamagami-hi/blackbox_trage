use anyhow::Result;

use super::super::book::Book;
use super::super::journal::Journal;
use super::super::orders::{EntryOrder, ExitOrder};
use super::super::records::{Aborted, Established, Event, Settled};
use super::{EntryOutcome, MISSED, charges_of, commit};
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, expected_net_after_fill, net_debit, realised_net, signed_payoff,
};
use crate::common::fees::RateCard;
use crate::common::money::{Money, format_rupees, sum};

pub(crate) async fn finish_entry(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    order: &EntryOrder,
) -> Result<EntryOutcome> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} left the book mid-entry"))?;
    let residual: [u32; BOX_LEGS] = std::array::from_fn(|at| held.legs[at].filled_units);
    let complete = held
        .legs
        .iter()
        .all(|leg| leg.filled_units == leg.intent.quantity_units);

    if !complete {
        return abort_entry(
            journal,
            book,
            identifier,
            &order.card,
            "the book could not fill every leg at its limit".to_owned(),
        )
        .await;
    }

    let filled = filled_debit(book, identifier)?;
    let gross_edge = signed_payoff(
        order.proposal.direction,
        order.proposal.width_units,
        order.proposal.quantity,
    )
    .and_then(|payoff| payoff.sub(filled))
    .ok_or_else(|| anyhow::anyhow!("the gross edge the fills give overflowed"))?;
    let entry_charges = entry_charges_of(book, identifier, &order.card)?;
    let exit_charge_estimate = exit_estimate_of(book, identifier, &order.card)?;
    let expected_net = expected_net_after_fill(
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        &order.budgets,
    )
    .ok_or_else(|| anyhow::anyhow!("the entry net after the fill overflowed"))?;
    if expected_net < order.budgets.entry_gate {
        commit(
            journal,
            book,
            Event::Aborted(Aborted {
                intent: identifier.to_owned(),
                detail: format!(
                    "{MISSED} the fills give an expected net of {}, below the entry gate of {}, \
                     so every filled leg is unwound",
                    format_rupees(expected_net),
                    format_rupees(order.budgets.entry_gate)
                ),
                residual_units: residual,
                charges_units: entry_charges.units(),
            }),
        )
        .await?;
        return Ok(EntryOutcome::Missed);
    }
    commit(
        journal,
        book,
        Event::Established(Established {
            intent: identifier.to_owned(),
            filled_debit_units: filled.units(),
            entry_charges_units: entry_charges.units(),
            gross_edge_units: gross_edge.units(),
            expected_net_units: expected_net.units(),
        }),
    )
    .await?;
    Ok(EntryOutcome::Established)
}

pub(crate) async fn finish_exit(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    order: &ExitOrder,
) -> Result<bool> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} left the book mid-exit"))?;
    let attempt = held
        .exit
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("{identifier} has no exit attempt"))?;
    if !attempt
        .legs
        .iter()
        .all(|leg| leg.filled_units == leg.intent.quantity_units)
    {
        return Ok(false);
    }
    let position = held
        .position
        .ok_or_else(|| anyhow::anyhow!("{identifier} was never established"))?;
    let credit = net_debit(
        attempt
            .legs
            .iter()
            .map(|leg| (leg.intent.side, leg.turnover)),
    )
    .and_then(Money::negated)
    .ok_or_else(|| anyhow::anyhow!("the closing credit overflowed"))?;
    let incurred = position
        .entry_charges_incurred
        .add(sum(order.closing.iter().map(|leg| leg.charges)).unwrap_or(Money::ZERO))
        .ok_or_else(|| anyhow::anyhow!("the incurred charges overflowed"))?;
    let realised = realised_net(position.filled_debit, credit, incurred)
        .ok_or_else(|| anyhow::anyhow!("the realised result overflowed"))?;

    commit(
        journal,
        book,
        Event::Settled(Settled {
            intent: identifier.to_owned(),
            reason: order.reason,
            exit_credit_units: credit.units(),
            charges_incurred_units: incurred.units(),
            realised_net_units: realised.units(),
        }),
    )
    .await?;
    Ok(true)
}

pub(crate) async fn abort_entry(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    card: &RateCard,
    detail: String,
) -> Result<EntryOutcome> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} left the book mid-entry"))?;
    let residual: [u32; BOX_LEGS] = std::array::from_fn(|at| held.legs[at].filled_units);
    let incurred = entry_charges_of(book, identifier, card)?;
    commit(
        journal,
        book,
        Event::Aborted(Aborted {
            intent: identifier.to_owned(),
            detail,
            residual_units: residual,
            charges_units: incurred.units(),
        }),
    )
    .await?;
    Ok(EntryOutcome::Aborted {
        residual: residual.iter().any(|units| *units > 0),
    })
}

fn entry_charges_of(book: &Book, identifier: &str, card: &RateCard) -> Result<Money> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    charges_of(
        card,
        held.legs.iter().map(|leg| (leg.intent.side, leg.turnover)),
    )
    .ok_or_else(|| anyhow::anyhow!("the incurred entry charges could not be priced"))
}

fn exit_estimate_of(book: &Book, identifier: &str, card: &RateCard) -> Result<Money> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    charges_of(
        card,
        held.legs
            .iter()
            .map(|leg| (leg.intent.side.reversed(), leg.turnover)),
    )
    .ok_or_else(|| anyhow::anyhow!("the exit estimate on the fills could not be priced"))
}

fn filled_debit(book: &Book, identifier: &str) -> Result<Money> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    net_debit(held.legs.iter().map(|leg| (leg.intent.side, leg.turnover)))
        .ok_or_else(|| anyhow::anyhow!("the filled debit overflowed"))
}
