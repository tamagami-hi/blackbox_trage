use anyhow::{Result, bail};

use super::book::Book;
use super::boxes::BoxState;
use super::driver::{Working, commit, work};
use super::journal::Journal;
use super::plan::{MarginHold, entry_intent, exit_intent};
use super::records::{
    Aborted, BoxPhase, Established, Event, MarginBasis, Mode, Settled, intent_id,
};
use super::synthetic::{
    DAY, LOWER_STRIKE, MARGIN_RUPEES, UPPER_STRIKE, budgets, closing_book, entry_book, execution,
    exit_policy, format_units, identity, thin_book, units,
};
use crate::strategy::box_math::{
    BOX_LEGS, BoxRequest, ClosingLeg, Direction, LegQuote, evaluate_entry, evaluate_exit,
    expected_net_after_fill, net_debit, plan_exit, realised_net,
};
use crate::strategy::fees::DHAN_NSE_OPTIONS;
use crate::strategy::money::{Money, format_rupees, sum};

pub(super) async fn establish(journal: &mut Journal, book: &mut Book) -> Result<bool> {
    let budgets = budgets();
    let quotes = entry_book();
    let economics = match evaluate_entry(&request(&quotes), &DHAN_NSE_OPTIONS, &budgets) {
        Ok(economics) => economics,
        Err(reason) => bail!("the walkthrough box is unavailable: {}", reason.label()),
    };

    let identity = identity();
    let intent = entry_intent(
        intent_id(DAY, 1),
        Mode::Paper,
        &identity,
        &economics,
        MarginHold {
            amount: Money::from_rupees(MARGIN_RUPEES),
            basis: MarginBasis::Estimated,
        },
        &execution(),
        None,
    );

    println!(
        "\nentry intent {} on {} {} width {} quantity {}",
        intent.intent,
        identity.symbol,
        economics.direction.label(),
        format_units(economics.width_units),
        economics.quantity.units()
    );
    println!(
        "  debit {} gross {} charges {}+{} expected net {}",
        format_rupees(economics.debit),
        format_rupees(economics.gross_edge),
        format_rupees(economics.entry_charges),
        format_rupees(economics.exit_charge_estimate),
        format_rupees(economics.expected_net)
    );
    println!(
        "  margin {} recorded as {}, because no exact broker call exists yet",
        format_rupees(Money::from_rupees(MARGIN_RUPEES)),
        MarginBasis::Estimated.label()
    );

    let legs = intent.legs;
    let buy_first = intent.buy_first;
    let identifier = intent.intent.clone();
    commit(journal, book, Event::EntryIntent(intent)).await?;
    work(
        journal,
        book,
        &Working {
            intent: identifier.clone(),
            phase: BoxPhase::Entry,
            attempt: 0,
            legs,
            buy_first,
        },
        &quotes,
    )
    .await?;

    let filled = filled_debit(book, &identifier)?;
    let expected_net = expected_net_after_fill(
        economics.gross_edge,
        economics.entry_charges,
        economics.exit_charge_estimate,
        &budgets,
    )
    .unwrap_or(Money::ZERO);
    commit(
        journal,
        book,
        Event::Established(Established {
            intent: identifier.clone(),
            filled_debit_units: filled.units(),
            entry_charges_units: economics.entry_charges.units(),
            gross_edge_units: economics.gross_edge.units(),
            expected_net_units: expected_net.units(),
        }),
    )
    .await?;

    let held = book
        .get(&identifier)
        .ok_or_else(|| anyhow::anyhow!("the established box is missing"))?;
    println!(
        "  {} on a filled debit of {}, entry net after the fill {}",
        held.state.label(),
        format_rupees(filled),
        format_rupees(expected_net)
    );
    Ok(held.position.is_some())
}

pub(super) async fn settle(journal: &mut Journal, book: &mut Book) -> Result<bool> {
    let identifier = intent_id(DAY, 1);
    let quotes = closing_book();
    let position = book
        .get(&identifier)
        .and_then(|held| held.position)
        .ok_or_else(|| anyhow::anyhow!("there is no open box to close"))?;

    let closing = match plan_exit(&position, &quotes, &DHAN_NSE_OPTIONS) {
        Ok(closing) => closing,
        Err(reason) => bail!("the closing walk is unavailable: {}", reason.label()),
    };
    let economics = match evaluate_exit(&position, &closing, &exit_policy(), false) {
        Ok(economics) => economics,
        Err(reason) => bail!("the exit is unpriceable: {}", reason.label()),
    };
    let Some(reason) = economics.reason else {
        bail!("the closing book did not trigger an exit, so the walkthrough proves nothing");
    };

    println!(
        "\nexit intent {} reason {} credit {} net {} remaining edge {}",
        identifier,
        reason.label(),
        format_rupees(economics.closing_credit),
        format_rupees(economics.net_pnl),
        format_rupees(economics.remaining_edge)
    );

    let exit = exit_intent(
        identifier.clone(),
        1,
        &identity(),
        &position,
        &closing,
        &economics,
        reason,
    );
    let legs = exit.legs;
    let buy_first = book
        .get(&identifier)
        .is_some_and(|held| held.entry.buy_first);
    commit(journal, book, Event::ExitIntent(exit)).await?;
    work(
        journal,
        book,
        &Working {
            intent: identifier.clone(),
            phase: BoxPhase::Exit,
            attempt: 1,
            legs,
            buy_first,
        },
        &quotes,
    )
    .await?;

    let credit = exit_credit(book, &identifier)?;
    let incurred = position
        .entry_charges_incurred
        .add(exit_charges(&closing))
        .ok_or_else(|| anyhow::anyhow!("the incurred charges overflowed"))?;
    let realised = realised_net(position.filled_debit, credit, incurred)
        .ok_or_else(|| anyhow::anyhow!("the realised result overflowed"))?;

    commit(
        journal,
        book,
        Event::Settled(Settled {
            intent: identifier.clone(),
            reason,
            exit_credit_units: credit.units(),
            charges_incurred_units: incurred.units(),
            realised_net_units: realised.units(),
        }),
    )
    .await?;

    let held = book
        .get(&identifier)
        .ok_or_else(|| anyhow::anyhow!("the settled box is missing"))?;
    println!(
        "  {} realised {} on charges {}, margin held {}",
        held.state.label(),
        format_rupees(realised),
        format_rupees(incurred),
        format_rupees(held.reserved)
    );
    Ok(held.state == BoxState::Closed)
}

pub(super) async fn abort(journal: &mut Journal, book: &mut Book) -> Result<()> {
    let quotes = entry_book();
    let Ok(economics) = evaluate_entry(&request(&quotes), &DHAN_NSE_OPTIONS, &budgets()) else {
        bail!("the abort fixture could not be priced");
    };

    let intent = entry_intent(
        intent_id(DAY, 2),
        Mode::Paper,
        &identity(),
        &economics,
        MarginHold {
            amount: Money::from_rupees(MARGIN_RUPEES),
            basis: MarginBasis::Estimated,
        },
        &execution(),
        None,
    );
    let identifier = intent.intent.clone();
    let legs = intent.legs;
    let buy_first = intent.buy_first;
    println!("\nsecond box {identifier} meets a book that only half fills");
    commit(journal, book, Event::EntryIntent(intent)).await?;

    work(
        journal,
        book,
        &Working {
            intent: identifier.clone(),
            phase: BoxPhase::Entry,
            attempt: 0,
            legs,
            buy_first,
        },
        &thin_book(),
    )
    .await?;

    let residual = residual(book, &identifier)?;
    commit(
        journal,
        book,
        Event::Aborted(Aborted {
            intent: identifier.clone(),
            detail: "the entry book could not fill every leg".to_owned(),
            residual_units: residual,
        }),
    )
    .await?;

    let held = book
        .get(&identifier)
        .ok_or_else(|| anyhow::anyhow!("the aborted box is missing"))?;
    println!(
        "  {} with residual {:?}, margin still held {}",
        held.state.label(),
        residual,
        format_rupees(held.reserved)
    );
    Ok(())
}

fn request<'quotes>(quotes: &'quotes [LegQuote; BOX_LEGS]) -> BoxRequest<'quotes> {
    BoxRequest {
        legs: quotes,
        lower_strike_units: units(LOWER_STRIKE),
        upper_strike_units: units(UPPER_STRIKE),
        direction: Direction::Long,
        lot_multiplier: 1,
    }
}

fn filled_debit(book: &Book, intent: &str) -> Result<Money> {
    let held = book
        .get(intent)
        .ok_or_else(|| anyhow::anyhow!("{intent} is not on the book"))?;
    net_debit(held.legs.iter().map(|leg| (leg.intent.side, leg.turnover)))
        .ok_or_else(|| anyhow::anyhow!("the filled debit overflowed"))
}

fn exit_credit(book: &Book, intent: &str) -> Result<Money> {
    let held = book
        .get(intent)
        .ok_or_else(|| anyhow::anyhow!("{intent} is not on the book"))?;
    let attempt = held
        .exit
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("{intent} has no exit attempt"))?;
    net_debit(
        attempt
            .legs
            .iter()
            .map(|leg| (leg.intent.side, leg.turnover)),
    )
    .and_then(Money::negated)
    .ok_or_else(|| anyhow::anyhow!("the closing credit overflowed"))
}

fn residual(book: &Book, intent: &str) -> Result<[u32; BOX_LEGS]> {
    let held = book
        .get(intent)
        .ok_or_else(|| anyhow::anyhow!("{intent} is not on the book"))?;
    Ok(std::array::from_fn(|at| held.legs[at].filled_units))
}

fn exit_charges(closing: &[ClosingLeg; BOX_LEGS]) -> Money {
    sum(closing.iter().map(|leg| leg.charges)).unwrap_or(Money::ZERO)
}

#[cfg(test)]
#[path = "../../tests/execution/walkthrough.rs"]
mod tests;
