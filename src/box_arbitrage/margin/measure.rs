use std::collections::BTreeMap;

use super::batch::Staged;
use super::exact::{Exact, Measure, Note, box_key_of, settle};
use super::table::required;
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::orders::{Command, EntryOrder, MarginEstimate};
use crate::common::depth::Side;
use crate::common::money::format_rupees;
use crate::server::state::now_millis;

const BASIS_POINTS: i128 = 10_000;
const NO_PAD_PERCENT: u32 = 100;

pub(crate) type Early = BTreeMap<u64, (EntryOrder, Exact)>;

pub(crate) async fn measured_early(orders: Vec<(u64, EntryOrder)>, stage: &impl Measure) -> Early {
    let exact =
        futures_util::future::join_all(orders.iter().map(|(_, order)| stage.measure(order))).await;
    orders
        .into_iter()
        .zip(exact)
        .map(|((ticket, order), exact)| (ticket, (order, exact)))
        .collect()
}

pub(crate) fn raised(fed: &EntryOrder, quoted: &EntryOrder) -> bool {
    fed.proposal
        .legs
        .iter()
        .zip(&quoted.proposal.legs)
        .any(|(fed, quoted)| quoted.side == Side::Buy && quoted.limit > fed.limit)
}

fn reusable<'early>(
    early: &'early Early,
    ticket: u64,
    order: &EntryOrder,
) -> Option<&'early Exact> {
    early
        .get(&ticket)
        .filter(|(fed, _)| !raised(fed, order))
        .map(|(_, exact)| exact)
}

pub(crate) fn estimate_of(stage: &impl Measure, order: &EntryOrder) -> Option<MarginEstimate> {
    let (per_lot, observed_at_ms) = stage.estimate(&box_key_of(order))?;
    Some(MarginEstimate {
        amount: required(per_lot, order.execution.lot_multiplier, NO_PAD_PERCENT)?,
        observed_at_ms,
    })
}

pub(crate) fn gap_basis_points(
    exact: crate::common::money::Money,
    estimate: &MarginEstimate,
) -> Option<i64> {
    let over = exact.units().checked_sub(estimate.amount.units())?;
    let scaled = over
        .checked_mul(BASIS_POINTS)?
        .checked_div(estimate.amount.units())?;
    i64::try_from(scaled).ok()
}

fn gap_note(order: &EntryOrder, exact: &Exact, now_ms: i64) -> Option<(Note, i64)> {
    let (Exact::Measured(amount), Some(estimate)) = (exact, order.margin.estimate) else {
        return None;
    };
    let basis_points = gap_basis_points(*amount, &estimate)?;
    let sign = if basis_points < 0 { "-" } else { "+" };
    let note = Note::Execution(format!(
        "{}: exact margin {} against Margin Sense's {} measured {}s earlier ({sign}{}.{:02}%)",
        order.proposal.identity.box_key,
        format_rupees(*amount),
        format_rupees(estimate.amount),
        now_ms.saturating_sub(estimate.observed_at_ms) / 1_000,
        basis_points.unsigned_abs() / 100,
        basis_points.unsigned_abs() % 100
    ));
    Some((note, basis_points))
}

pub(crate) async fn measured(
    staged: Vec<(u64, Staged)>,
    stage: &impl Measure,
    report: &impl Fn(Note),
    early: &Early,
) -> Vec<Ticketed> {
    let mut again = Vec::new();
    for (ticket, item) in &staged {
        if let Staged::Measuring(order) = item
            && reusable(early, *ticket, order).is_none()
        {
            again.push(order.as_ref());
        }
    }
    let fresh =
        futures_util::future::join_all(again.iter().map(|order| stage.measure(order))).await;
    drop(again);
    let mut fresh = fresh.into_iter();

    let mut forwarded = Vec::with_capacity(staged.len());
    for (ticket, item) in staged {
        let command = match item {
            Staged::Ready(command) => command,
            Staged::Measuring(mut order) => {
                let exact = match reusable(early, ticket, &order) {
                    Some(exact) => exact.clone(),
                    None => fresh.next().unwrap_or_else(|| {
                        Exact::Unmeasured("the margin measure was not answered".to_owned())
                    }),
                };
                if let Exact::Throttled(detail) = &exact {
                    report(super::exact::paused(
                        crate::dhan::pacing::Bucket::of_margin_calculator(),
                        detail,
                    ));
                }
                order.margin.estimate = estimate_of(stage, &order);
                if let Some((note, basis_points)) = gap_note(&order, &exact, now_millis()) {
                    report(note);
                    stage.gapped(basis_points);
                }
                let settled = settle(*order, &exact);
                if let Command::QuoteRefused(refusal) = &settled {
                    report(Note::Execution(refusal.detail.clone()));
                }
                settled
            }
        };
        forwarded.push(Ticketed { ticket, command });
    }
    forwarded
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/measure.rs"]
mod tests;
