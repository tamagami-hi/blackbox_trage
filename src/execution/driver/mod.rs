use std::time::Instant;

use anyhow::{Result, bail};

use super::book::Book;
use super::journal::Journal;
use super::orders::{EntryOrder, ExitOrder};
use super::paper::Liquidity;
use super::plan::{dispatch_order, entry_intent, exit_intent};
use super::records::{
    Aborted, Acknowledged, BoxPhase, Cancelled, Dispatched, Established, Event, Fill, LegIntent,
    Mode, Record, Settled, correlation, fill_id, intent_id,
};
use super::throttle::OrderMeter;
use crate::control::profiles::OrderType;
use crate::dhan_api::feed_packets::Depth;
use crate::dhan_api::orders::request::check_correlation;
use crate::market::clock::elapsed_us;
use crate::metrics::latency::LegStage;
use crate::strategy::box_math::{
    BOX_LEGS, expected_net_after_fill, net_debit, realised_net, signed_payoff,
};
use crate::strategy::fees::{LegCharges, RateCard};
use crate::strategy::money::{Money, Quantity, sum};

mod unwind;

pub(crate) use unwind::unwind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EntryOutcome {
    Established,
    Aborted { residual: bool },
}

#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) day: String,
    pub(crate) mode: Mode,
    pub(crate) sequence: u64,
    pub(crate) timings: Vec<(LegStage, u64)>,
    pub(crate) backend: Vec<u64>,
    pub(crate) established: Vec<u64>,
    pub(crate) orders: OrderMeter,
    pub(crate) order_seconds: Vec<i64>,
}

impl Session {
    pub(crate) fn next_intent(&mut self) -> String {
        self.sequence += 1;
        intent_id(&self.day, self.sequence)
    }

    pub(crate) fn note(&mut self, stage: LegStage, since: Instant) {
        self.timings.push((stage, elapsed_us(since)));
    }

    pub(crate) fn drain_timings(&mut self) -> Vec<(LegStage, u64)> {
        std::mem::take(&mut self.timings)
    }

    pub(crate) fn note_backend(&mut self, since: Instant) {
        self.backend.push(elapsed_us(since));
    }

    pub(crate) fn drain_backend(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.backend)
    }

    pub(crate) fn note_established(&mut self, tick_at: Instant) {
        self.established.push(elapsed_us(tick_at));
    }

    pub(crate) fn drain_established(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.established)
    }

    pub(crate) fn drain_order_seconds(&mut self) -> Vec<i64> {
        std::mem::take(&mut self.order_seconds)
    }
}

pub(crate) async fn enter(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
    order: &EntryOrder,
) -> Result<(String, EntryOutcome)> {
    let identifier = session.next_intent();
    let intent = entry_intent(identifier.clone(), session.mode, order);
    let legs = intent.legs;
    let buy_first = intent.buy_first;
    let order_type = intent.order_type;
    commit(journal, book, Event::EntryIntent(intent)).await?;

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
        },
        &quotes,
        session,
    )
    .await?;

    let outcome = finish_entry(journal, book, &identifier, order).await?;
    Ok((identifier, outcome))
}

pub(crate) async fn exit(
    journal: &mut Journal,
    book: &mut Book,
    quantity: Quantity,
    order: &ExitOrder,
    session: &mut Session,
) -> Result<bool> {
    let identifier = order.intent.to_string();
    let attempt = next_attempt(book, &identifier);
    let intent = exit_intent(identifier.clone(), attempt, quantity, order);
    let legs = intent.legs;
    let order_type = intent.order_type;
    let buy_first = book
        .get(&identifier)
        .is_some_and(|held| held.entry.buy_first);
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
        },
        &order.quotes,
        session,
    )
    .await?;

    finish_exit(journal, book, &identifier, order).await
}

pub(super) struct Working {
    pub(super) intent: String,
    pub(super) phase: BoxPhase,
    pub(super) attempt: u32,
    pub(super) legs: [LegIntent; BOX_LEGS],
    pub(super) buy_first: bool,
    pub(super) order_type: OrderType,
}

pub(super) async fn work(
    journal: &mut Journal,
    book: &mut Book,
    working: &Working,
    quotes: &[Depth; BOX_LEGS],
    session: &mut Session,
) -> Result<()> {
    let mut liquidity = Liquidity::default();
    let Working {
        intent,
        phase,
        attempt,
        legs,
        buy_first,
        order_type,
    } = working;
    for at in dispatch_order(legs, *buy_first) {
        if legs[at].quantity_units == 0 {
            continue;
        }
        session.orders.pace().await?;
        session
            .order_seconds
            .push(crate::server::state::now_millis().div_euclid(1_000));
        let tag = correlation(intent, *phase, *attempt, at);
        let leg_began = Instant::now();
        commit(
            journal,
            book,
            Event::Dispatched(Dispatched {
                intent: intent.clone(),
                phase: *phase,
                leg: at,
                correlation: tag.clone(),
            }),
        )
        .await?;
        session.note(LegStage::Dispatch, leg_began);
        commit(
            journal,
            book,
            Event::Acknowledged(Acknowledged {
                intent: intent.clone(),
                phase: *phase,
                leg: at,
                broker_ref: format!("paper-{tag}"),
            }),
        )
        .await?;
        session.note(LegStage::Acknowledged, leg_began);

        let outcome = liquidity.take(&quotes[at], &legs[at], *order_type);
        let mut first_fill = true;
        for (level, fill) in outcome.fills().enumerate() {
            commit(
                journal,
                book,
                Event::Fill(Fill {
                    intent: intent.clone(),
                    phase: *phase,
                    leg: at,
                    fill_id: fill_id(intent, *phase, *attempt, at, level),
                    price_units: fill.price_units,
                    quantity_units: fill.quantity_units,
                }),
            )
            .await?;
            if first_fill {
                session.note(LegStage::FirstFill, leg_began);
                first_fill = false;
            }
        }
        if outcome.filled_units > 0 {
            session.note(LegStage::FinalFill, leg_began);
        }
        if outcome.filled_units < legs[at].quantity_units {
            commit(
                journal,
                book,
                Event::Cancelled(Cancelled {
                    intent: intent.clone(),
                    phase: *phase,
                    leg: at,
                }),
            )
            .await?;
        }
    }
    Ok(())
}

async fn finish_entry(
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
        let incurred = entry_charges_of(book, identifier, &order.card)?;
        commit(
            journal,
            book,
            Event::Aborted(Aborted {
                intent: identifier.to_owned(),
                detail: "the book could not fill every leg at its limit".to_owned(),
                residual_units: residual,
                charges_units: incurred.units(),
            }),
        )
        .await?;
        return Ok(EntryOutcome::Aborted {
            residual: residual.iter().any(|units| *units > 0),
        });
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

async fn finish_exit(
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

pub(super) fn charges_of(
    card: &RateCard,
    legs: impl IntoIterator<Item = (crate::strategy::depth::Side, Money)>,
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

fn filled_debit(book: &Book, identifier: &str) -> Result<Money> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    net_debit(held.legs.iter().map(|leg| (leg.intent.side, leg.turnover)))
        .ok_or_else(|| anyhow::anyhow!("the filled debit overflowed"))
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
#[path = "../../../tests/execution/driver.rs"]
mod tests;
