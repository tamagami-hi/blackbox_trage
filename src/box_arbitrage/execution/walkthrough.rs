use std::sync::Arc;

use anyhow::{Result, bail};

use super::book::Book;
use super::boxes::BoxState;
use super::driver::{EntryOutcome, Session, enter, exit, finish_entry, unwind};
use super::journal::Journal;
use super::orders::{
    EntryOrder, EntryProposal, ExitBasis, ExitOrder, MarginHold, Pricing, Quoting, UnwindLeg,
    UnwindOrder,
};
use super::records::MarginBasis;
use super::synthetic::{
    DAY, LOWER_STRIKE, MARGIN_RUPEES, UPPER_STRIKE, budgets, closing_book, entry_book, execution,
    exit_policy, format_units, identity, thin_book, units,
};
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, BoxRequest, Direction, Forced, LegQuote, Role, evaluate_entry, evaluate_exit,
    net_debit, plan_exit,
};
use crate::common::depth::walk;
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, format_rupees};

pub(super) fn session() -> Session {
    Session {
        day: DAY.to_owned(),
        placer: super::venue::Placer::Paper,
        venue: None,
        sequence: 0,
        timings: Vec::new(),
        backend: Vec::new(),
        established: Vec::new(),
        orders: super::throttle::OrderMeter::default(),
        order_seconds: Vec::new(),
        endings: Vec::new(),
        paper: crate::box_arbitrage::execution::paper::PaperBooks::default(),
    }
}

pub(crate) fn order(quotes: &[LegQuote; BOX_LEGS]) -> Result<EntryOrder> {
    let budgets = budgets();
    let request = BoxRequest {
        legs: quotes,
        lower_strike_units: units(LOWER_STRIKE),
        upper_strike_units: units(UPPER_STRIKE),
        direction: Direction::Long,
        lot_multiplier: 1,
    };
    let economics = match evaluate_entry(&request, &DHAN_NSE_OPTIONS, &budgets) {
        Ok(economics) => economics,
        Err(reason) => bail!("the walkthrough box is unavailable: {}", reason.label()),
    };
    Ok(EntryOrder {
        proposal: EntryProposal::from_economics(identity(), &economics, quotes),
        margin: MarginHold {
            amount: Money::from_rupees(MARGIN_RUPEES),
            basis: MarginBasis::Estimated,
            cached: Money::from_rupees(MARGIN_RUPEES),
            headroom: None,
            estimate: None,
        },
        budgets,
        execution: execution(),
        card: DHAN_NSE_OPTIONS,
        profile_revision: None,
        tick_at: None,
        sources: None,
        quoting: Quoting {
            tick_size_units: quotes[0].terms.tick_size_units,
            pricing: Pricing::Depth { pad_percent: 0 },
            twenty_decided: false,
            generation: 0,
            book_revisions: [0; BOX_LEGS],
        },
    })
}

pub(super) async fn establish(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
) -> Result<String> {
    let quotes = entry_book();
    let order = order(&quotes)?;
    let proposal = &order.proposal;

    println!(
        "\nentry proposal on {} {} width {} quantity {}",
        proposal.identity.symbol,
        proposal.direction.label(),
        format_units(proposal.width_units),
        proposal.quantity.units()
    );
    println!(
        "  debit {} gross {} charges {}+{} expected net {}",
        format_rupees(proposal.debit),
        format_rupees(proposal.gross_edge),
        format_rupees(proposal.entry_charges),
        format_rupees(proposal.exit_charge_estimate),
        format_rupees(proposal.expected_net)
    );
    println!(
        "  margin {} recorded as {}, because no exact broker call exists yet",
        format_rupees(order.margin.amount),
        order.margin.basis.label()
    );

    let (identifier, outcome) = enter(journal, book, session, &order).await?;
    let held = book
        .get(&identifier)
        .ok_or_else(|| anyhow::anyhow!("the entry left the book"))?;
    println!(
        "  {identifier} is {} after {} records",
        held.state.label(),
        journal.written()
    );
    if outcome != Some(EntryOutcome::Established) {
        bail!("the walkthrough box did not establish");
    }
    Ok(identifier)
}

pub(super) async fn settle(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    session: &mut Session,
) -> Result<bool> {
    let quotes = closing_book();
    let position = book
        .get(identifier)
        .and_then(|held| held.position)
        .ok_or_else(|| anyhow::anyhow!("there is no open box to close"))?;

    let closing = match plan_exit(&position, &quotes, &DHAN_NSE_OPTIONS) {
        Ok(closing) => closing,
        Err(reason) => bail!("the closing walk is unavailable: {}", reason.label()),
    };
    let economics = match evaluate_exit(&position, &closing, &exit_policy(), Forced::No) {
        Ok(economics) => economics,
        Err(reason) => bail!("the exit is unpriceable: {}", reason.label()),
    };
    let Some(reason) = economics.reason else {
        bail!("the closing book did not trigger an exit, so the walkthrough proves nothing");
    };

    println!(
        "\nexit {identifier} reason {} credit {} net {} remaining edge {}",
        reason.label(),
        format_rupees(economics.closing_credit),
        format_rupees(economics.net_pnl),
        format_rupees(economics.remaining_edge)
    );

    let order = ExitOrder {
        intent: Arc::from(identifier),
        reason,
        closing,
        security_ids: identity().security_ids,
        quotes: std::array::from_fn(|at| quotes[at].depth),
        closing_credit: economics.closing_credit,
        exit_charge_estimate: economics.exit_charge_estimate,
        net_pnl: economics.net_pnl,
        realisable_net: economics.realisable_net,
        card: DHAN_NSE_OPTIONS,
        order_type: crate::control::profiles::OrderType::Limit,
        aggressive_limit_ticks: 0,
        basis: ExitBasis {
            position,
            policy: exit_policy(),
            forced: Forced::No,
            terms: std::array::from_fn(|at| quotes[at].terms),
            generation: 0,
            book_revisions: [0; BOX_LEGS],
        },
    };
    let settled = exit(journal, book, position.quantity, &order, session).await?;

    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("the settled box is missing"))?;
    println!(
        "  {} margin held {}, realised {}",
        held.state.label(),
        format_rupees(held.reserved),
        held.settled.as_ref().map_or_else(
            || "nothing yet".to_owned(),
            |record| format_rupees(Money::from_units(record.realised_net_units))
        )
    );
    Ok(settled == Some(true) && held.state == BoxState::Closed)
}

pub(super) async fn abort(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
) -> Result<String> {
    let quotes = thin_book();
    let order = order(&entry_book())?;
    println!("\na second box, a moment later, meets a book that only half fills");
    session.paper = crate::box_arbitrage::execution::paper::PaperBooks::default();

    let thin = EntryOrder {
        proposal: EntryProposal {
            legs: std::array::from_fn(|at| {
                let mut leg = order.proposal.legs[at];
                leg.depth = quotes[at].depth;
                leg
            }),
            ..order.proposal.clone()
        },
        ..order
    };
    let (identifier, outcome) = enter(journal, book, session, &thin).await?;
    let outcome = match outcome {
        Some(decided) => Some(decided),
        None => Some(finish_entry(journal, book, &identifier, &thin).await?),
    };

    let held = book
        .get(&identifier)
        .ok_or_else(|| anyhow::anyhow!("the aborted box is missing"))?;
    let filled: Vec<u32> = held.legs.iter().map(|leg| leg.filled_units).collect();
    println!(
        "  {identifier} is {} with fills {filled:?}, margin still held {}",
        held.state.label(),
        format_rupees(held.reserved)
    );
    if outcome == Some(EntryOutcome::Established) {
        bail!("the thin book should not have established a box");
    }
    Ok(identifier)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/walkthrough.rs"]
mod tests;

pub(super) async fn unwind_the_residual(
    journal: &mut Journal,
    book: &mut Book,
    identifier: &str,
    session: &mut Session,
) -> Result<bool> {
    let quotes = entry_book();
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    let residual = held.residual_units();
    let opened: [crate::common::depth::Side; BOX_LEGS] =
        std::array::from_fn(|at| held.legs[at].intent.side);
    let ids = identity().security_ids;

    println!("\nunwinding {identifier} against a residual of {residual:?}");
    let legs: [Option<UnwindLeg>; BOX_LEGS] = std::array::from_fn(|at| {
        let side = opened[at].reversed();
        let units = residual[at];
        let (limit, turnover) = match crate::common::money::Quantity::from_units(units) {
            Some(quantity) => {
                let summary = walk(&quotes[at].depth, side, quantity)?;
                (
                    Some(summary.limit_price(quotes[at].terms.tick_size_units)?),
                    summary.turnover,
                )
            }
            None => (None, Money::ZERO),
        };
        Some(UnwindLeg {
            role: Role::ORDER[at],
            side,
            security_id: ids[at],
            quantity_units: units,
            limit,
            reference_turnover: turnover,
            depth: quotes[at].depth,
            tick_units: quotes[at].terms.tick_size_units,
        })
    });
    let legs = [
        legs[0].ok_or_else(|| anyhow::anyhow!("the unwind could not be priced"))?,
        legs[1].ok_or_else(|| anyhow::anyhow!("the unwind could not be priced"))?,
        legs[2].ok_or_else(|| anyhow::anyhow!("the unwind could not be priced"))?,
        legs[3].ok_or_else(|| anyhow::anyhow!("the unwind could not be priced"))?,
    ];
    let reference_credit = net_debit(legs.iter().map(|leg| (leg.side, leg.reference_turnover)))
        .and_then(Money::negated)
        .ok_or_else(|| anyhow::anyhow!("the unwind credit overflowed"))?;

    let order = UnwindOrder {
        intent: Arc::from(identifier),
        legs,
        reference_credit,
        card: DHAN_NSE_OPTIONS,
    };
    let flat = unwind(journal, book, &order, session).await?;

    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} left the book"))?;
    println!(
        "  {} residual {:?}, margin held {}",
        held.state.label(),
        held.residual_units(),
        format_rupees(held.reserved)
    );
    Ok(flat == Some(true))
}
