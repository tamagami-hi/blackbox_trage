use anyhow::Result;

use super::super::book::Book;
use super::super::boxes::BoxRecord;
use super::super::journal::Journal;
use super::super::legs::LegRecord;
use super::super::records::{BoxPhase, LegIntent, correlation};
use super::super::rounds::{LegView, Phase, round, within_limit};
use super::dispatch::{Working, work};
use super::{Session, terms_of};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::control::profiles::OrderType;
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::request::Kind;

#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub(crate) attempt: u32,
    pub(crate) legs: [LegIntent; BOX_LEGS],
    pub(crate) quotes: [Depth; BOX_LEGS],
    pub(crate) taken: [u32; BOX_LEGS],
}

pub(super) fn legs_of(held: &BoxRecord, phase: BoxPhase) -> Option<&[LegRecord; BOX_LEGS]> {
    match phase {
        BoxPhase::Entry => Some(&held.legs),
        BoxPhase::Exit => held.exit.as_ref().map(|attempt| &attempt.legs),
        BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| &attempt.legs),
    }
}

const fn phase_of(phase: BoxPhase) -> Phase {
    match phase {
        BoxPhase::Entry => Phase::Opening,
        BoxPhase::Exit | BoxPhase::Unwind => Phase::Closing,
    }
}

fn views(
    book: &Book,
    (identifier, phase): (&str, BoxPhase),
    plan: (u32, &[LegIntent; BOX_LEGS]),
    quotes: &[Depth; BOX_LEGS],
) -> Option<[LegView; BOX_LEGS]> {
    let (attempt, legs) = plan;
    let records = legs_of(book.get(identifier)?, phase)?;
    let opening = phase == BoxPhase::Entry;
    Some(std::array::from_fn(|at| {
        let record = &records[at];
        let leg = &legs[at];
        let tag = correlation(identifier, phase, attempt, at);
        let sent_this_attempt = record.correlation.as_deref() == Some(tag.as_str());
        let held = if opening {
            record.filled_units
        } else {
            record.remaining_units()
        };
        LegView {
            side: record.intent.side,
            held,
            remaining: record.remaining_units(),
            working: record.working(),
            sendable: leg.quantity_units > 0
                && !sent_this_attempt
                && !record.is_filled()
                && (record.dispatched_at_ms.is_none() || record.ended()),
            failed: record.ended() && !record.is_filled(),
            available: within_limit(&quotes[at], leg.side, leg.limit_units),
        }
    }))
}

pub(super) fn next_round(book: &Book, working: &Working, quotes: &[Depth; BOX_LEGS]) -> Vec<usize> {
    views(
        book,
        (&working.intent, working.phase),
        (working.attempt, &working.legs),
        quotes,
    )
    .map(|legs| round(&legs, phase_of(working.phase)))
    .unwrap_or_default()
}

pub(crate) fn would_send(book: &Book, (identifier, phase): (&str, BoxPhase), plan: &Plan) -> bool {
    views(
        book,
        (identifier, phase),
        (plan.attempt, &plan.legs),
        &plan.quotes,
    )
    .is_some_and(|legs| !round(&legs, phase_of(phase)).is_empty())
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

pub(crate) async fn advance(
    journal: &mut Journal,
    book: &mut Book,
    session: &mut Session,
    (identifier, phase): (&str, BoxPhase),
    plan: &Plan,
) -> Result<usize> {
    let held = book
        .get(identifier)
        .ok_or_else(|| anyhow::anyhow!("{identifier} is not on the book"))?;
    let Some((current, order_type, kind)) = stage_of(held, phase) else {
        return Ok(0);
    };
    let attempt = if phase == BoxPhase::Entry {
        plan.attempt
    } else {
        current
    };
    let (validity, product) = terms_of(book, identifier)?;
    work(
        journal,
        book,
        &Working {
            intent: identifier.to_owned(),
            phase,
            attempt,
            legs: plan.legs,
            order_type,
            kind,
            validity,
            product,
            taken: plan.taken,
        },
        &plan.quotes,
        session,
    )
    .await
}

pub(crate) fn closing_plan(
    book: &Book,
    identifier: &str,
    phase: BoxPhase,
    quotes: [Depth; BOX_LEGS],
) -> Option<Plan> {
    let held = book.get(identifier)?;
    let records = legs_of(held, phase)?;
    let (attempt, _, _) = stage_of(held, phase)?;
    Some(Plan {
        attempt,
        legs: std::array::from_fn(|at| {
            let mut leg = records[at].intent;
            leg.quantity_units = records[at].remaining_units();
            leg
        }),
        quotes,
        taken: std::array::from_fn(|at| records[at].filled_units),
    })
}
