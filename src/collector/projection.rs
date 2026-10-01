use anyhow::{Result, anyhow};

use super::figures::{FigureRow, figure_row};
use super::history::realised;
use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::boxes::BoxRecord;
use crate::box_arbitrage::execution::legs::LegRecord;
use crate::box_arbitrage::execution::records::{BoxPhase, Event, Record};
use crate::market::clock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BoxRow {
    pub(crate) intent: String,
    pub(crate) trading_day: String,
    pub(crate) box_key: String,
    pub(crate) mode: &'static str,
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) direction: &'static str,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) quantity_units: i32,
    pub(crate) state: &'static str,
    pub(crate) opened_at_ms: i64,
    pub(crate) closed_at_ms: Option<i64>,
    pub(crate) expected_net_units: i64,
    pub(crate) gross_edge_units: i64,
    pub(crate) margin_units: i64,
    pub(crate) margin_basis: &'static str,
    pub(crate) rate_card_version: String,
    pub(crate) profile_revision: Option<i64>,
    pub(crate) exit_reason: Option<&'static str>,
    pub(crate) realised_net_units: Option<i64>,
    pub(crate) detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OrderRow {
    pub(crate) intent: String,
    pub(crate) phase: &'static str,
    pub(crate) attempt: i32,
    pub(crate) leg: i16,
    pub(crate) role: &'static str,
    pub(crate) side: &'static str,
    pub(crate) security_id: i32,
    pub(crate) limit_units: i64,
    pub(crate) quantity_units: i32,
    pub(crate) correlation: Option<String>,
    pub(crate) broker_ref: Option<String>,
    pub(crate) dispatched_at_ms: Option<i64>,
    pub(crate) acknowledged_at_ms: Option<i64>,
    pub(crate) filled_units: i32,
    pub(crate) turnover_units: i64,
    pub(crate) status: &'static str,
    pub(crate) rejection: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FillRow {
    pub(crate) fill_id: String,
    pub(crate) intent: String,
    pub(crate) phase: &'static str,
    pub(crate) leg: i16,
    pub(crate) price_units: i64,
    pub(crate) quantity_units: i32,
    pub(crate) filled_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EventRow {
    pub(crate) seq: i64,
    pub(crate) intent: String,
    pub(crate) kind: &'static str,
    pub(crate) happened_at_ms: i64,
    pub(crate) record: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Projection {
    pub(crate) journal_day: String,
    pub(crate) boxes: Vec<BoxRow>,
    pub(crate) orders: Vec<OrderRow>,
    pub(crate) fills: Vec<FillRow>,
    pub(crate) events: Vec<EventRow>,
    pub(crate) figures: Vec<FigureRow>,
}

fn big(field: &str, intent: &str, units: i128) -> Result<i64> {
    i64::try_from(units).map_err(|_| anyhow!("{field} of {intent} does not fit a BIGINT"))
}

fn int(field: &str, intent: &str, units: u32) -> Result<i32> {
    i32::try_from(units).map_err(|_| anyhow!("{field} of {intent} does not fit an INTEGER"))
}

fn small(leg: usize) -> i16 {
    i16::try_from(leg).unwrap_or(i16::MAX)
}

fn box_row(record: &BoxRecord, journal: &[Record]) -> Result<BoxRow> {
    let entry = &record.entry;
    let intent = entry.intent.as_str();
    let mine: Vec<&Record> = journal
        .iter()
        .filter(|candidate| candidate.event.intent() == intent)
        .collect();
    let realised_net_units = realised(&mine)
        .map(|units| big("realised net", intent, units))
        .transpose()?;
    Ok(BoxRow {
        intent: intent.to_owned(),
        trading_day: intent.get(..10).unwrap_or_default().to_owned(),
        box_key: entry.box_key.clone(),
        mode: entry.mode.label(),
        symbol: entry.symbol.clone(),
        expiry: entry.expiry.clone(),
        direction: entry.direction.label(),
        lower_strike_units: entry.lower_strike_units,
        upper_strike_units: entry.upper_strike_units,
        quantity_units: int("quantity", intent, entry.quantity_units)?,
        state: record.state.label(),
        opened_at_ms: record.opened_at_ms,
        closed_at_ms: record
            .resolved_at_ms
            .filter(|_| !record.state.holds_exposure()),
        expected_net_units: big("expected net", intent, entry.expected_net_units)?,
        gross_edge_units: big("gross edge", intent, entry.gross_edge_units)?,
        margin_units: big("margin", intent, entry.margin_units)?,
        margin_basis: entry.margin_basis.label(),
        rate_card_version: entry.rate_card_version.clone(),
        profile_revision: entry
            .profile_revision
            .and_then(|value| i64::try_from(value).ok()),
        exit_reason: record
            .settled
            .as_ref()
            .map(|settled| settled.reason.label())
            .or_else(|| {
                record
                    .exit
                    .as_ref()
                    .map(|attempt| attempt.intent.reason.label())
            }),
        realised_net_units,
        detail: record.detail.clone(),
    })
}

fn order_row(
    intent: &str,
    (phase, attempt): (BoxPhase, u32),
    at: usize,
    leg: &LegRecord,
) -> Result<OrderRow> {
    Ok(OrderRow {
        intent: intent.to_owned(),
        phase: phase.label(),
        attempt: int("attempt", intent, attempt)?,
        leg: small(at),
        role: leg.intent.role.label(),
        side: leg.intent.side.label(),
        security_id: leg.intent.security_id,
        limit_units: leg.intent.limit_units,
        quantity_units: int("leg quantity", intent, leg.intent.quantity_units)?,
        correlation: leg.correlation.clone(),
        broker_ref: leg.broker_ref.clone(),
        dispatched_at_ms: leg.dispatched_at_ms,
        acknowledged_at_ms: leg.acknowledged_at_ms,
        filled_units: int("filled", intent, leg.filled_units)?,
        turnover_units: big("turnover", intent, leg.turnover.units())?,
        status: leg.status().label(),
        rejection: leg.rejection.clone(),
    })
}

fn order_rows(record: &BoxRecord) -> Result<Vec<OrderRow>> {
    let intent = record.intent();
    let current = [
        ((BoxPhase::Entry, 0), Some(&record.legs)),
        (
            (
                BoxPhase::Exit,
                record.exit.as_ref().map_or(0, |held| held.intent.attempt),
            ),
            record.exit.as_ref().map(|held| &held.legs),
        ),
        (
            (
                BoxPhase::Unwind,
                record.unwind.as_ref().map_or(0, |held| held.intent.attempt),
            ),
            record.unwind.as_ref().map(|held| &held.legs),
        ),
    ];
    let finished = record
        .finished
        .iter()
        .map(|done| ((done.phase, done.attempt), Some(&done.legs)));
    let mut rows = Vec::new();
    for (attempt, legs) in current.into_iter().chain(finished) {
        for (at, leg) in legs.into_iter().flatten().enumerate() {
            if leg.intent.quantity_units > 0 {
                rows.push(order_row(intent, attempt, at, leg)?);
            }
        }
    }
    Ok(rows)
}

pub(super) fn day_start_ms(day: &str) -> Result<i64> {
    clock::day_began_ms(day)
}

fn event_rows(journal_day: &str, journal: &[Record]) -> Result<(Vec<EventRow>, Vec<FillRow>)> {
    let opened = day_start_ms(journal_day)?;
    let mut events = Vec::new();
    let mut fills = Vec::new();
    for record in journal.iter().filter(|record| record.at_ms >= opened) {
        let intent = record.event.intent();
        if let Event::Fill(fill) = &record.event {
            fills.push(FillRow {
                fill_id: fill.fill_id.clone(),
                intent: intent.to_owned(),
                phase: fill.phase.label(),
                leg: small(fill.leg),
                price_units: fill.price_units,
                quantity_units: int("fill quantity", intent, fill.quantity_units)?,
                filled_at_ms: record.at_ms,
            });
        }
        events.push(EventRow {
            seq: i64::try_from(record.seq)
                .map_err(|_| anyhow!("sequence {} overflows", record.seq))?,
            intent: intent.to_owned(),
            kind: record.event.label(),
            happened_at_ms: record.at_ms,
            record: serde_json::to_string(record)?,
        });
    }
    Ok((events, fills))
}

pub(crate) fn project(journal_day: &str, journal: &[Record], book: &Book) -> Result<Projection> {
    let (events, fills) = event_rows(journal_day, journal)?;
    let mut boxes = Vec::new();
    let mut orders = Vec::new();
    let mut figures = Vec::new();
    for record in book.iter() {
        boxes.push(box_row(record, journal)?);
        orders.extend(order_rows(record)?);
        figures.push(figure_row(record, journal)?);
    }
    Ok(Projection {
        journal_day: journal_day.to_owned(),
        boxes,
        orders,
        fills,
        events,
        figures,
    })
}

#[cfg(test)]
#[path = "../../tests/collector/projection.rs"]
mod tests;
