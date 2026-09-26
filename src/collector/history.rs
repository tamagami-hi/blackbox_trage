use serde::Serialize;

use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::boxes::{BoxRecord, BoxState};
use crate::box_arbitrage::execution::legs::LegRecord;
use crate::box_arbitrage::execution::records::{BoxPhase, Event, Record};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Role};
use crate::common::money::{Money, format_rupees};
use crate::control::profiles::OrderType;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Step {
    pub(crate) seq: u64,
    pub(crate) at_ms: i64,
    pub(crate) kind: &'static str,
    pub(crate) detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Order {
    pub(crate) phase: &'static str,
    pub(crate) role: &'static str,
    pub(crate) side: &'static str,
    pub(crate) security_id: i32,
    pub(crate) limit: String,
    pub(crate) quantity_units: u32,
    pub(crate) correlation: Option<String>,
    pub(crate) broker_ref: Option<String>,
    pub(crate) dispatched_at_ms: Option<i64>,
    pub(crate) acknowledged_at_ms: Option<i64>,
    pub(crate) filled_units: u32,
    pub(crate) average_price: Option<String>,
    pub(crate) fills: usize,
    pub(crate) status: &'static str,
    pub(crate) rejection: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Cycle {
    pub(crate) intent: String,
    pub(crate) box_key: String,
    pub(crate) mode: &'static str,
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) direction: &'static str,
    pub(crate) lower_strike: String,
    pub(crate) upper_strike: String,
    pub(crate) quantity_units: u32,
    pub(crate) state: &'static str,
    pub(crate) opened_at_ms: i64,
    pub(crate) established_at_ms: Option<i64>,
    pub(crate) closed_at_ms: Option<i64>,
    pub(crate) expected_net: String,
    pub(crate) gross_edge: String,
    pub(crate) margin: String,
    pub(crate) margin_basis: &'static str,
    pub(crate) rate_card_version: String,
    pub(crate) profile_revision: Option<u64>,
    pub(crate) exit_reason: Option<&'static str>,
    pub(crate) realised_net: Option<String>,
    pub(crate) entry_charges: Option<String>,
    pub(crate) exit_charges: Option<String>,
    pub(crate) detail: Option<String>,
    pub(crate) orders: Vec<Order>,
    pub(crate) steps: Vec<Step>,
}

use crate::common::money::format_units as rupees;

fn price(units: i64) -> String {
    rupees(i128::from(units))
}

fn legs(units: &[u32; BOX_LEGS]) -> String {
    units.map(|value| value.to_string()).join("/")
}

const fn order_type(kind: OrderType) -> &'static str {
    match kind {
        OrderType::Limit | OrderType::AggressiveLimit => "LIMIT",
        OrderType::Market => "MARKET",
    }
}

fn average(leg: &LegRecord) -> Option<String> {
    if leg.filled_units == 0 {
        return None;
    }
    let filled = i128::from(leg.filled_units);
    let turnover = leg.turnover.units();
    let rounded = (2 * turnover + filled) / (2 * filled);
    Some(rupees(rounded))
}

fn order(phase: BoxPhase, leg: &LegRecord) -> Order {
    Order {
        phase: phase.label(),
        role: leg.intent.role.label(),
        side: leg.intent.side.label(),
        security_id: leg.intent.security_id,
        limit: price(leg.intent.limit_units),
        quantity_units: leg.intent.quantity_units,
        correlation: leg.correlation.clone(),
        broker_ref: leg.broker_ref.clone(),
        dispatched_at_ms: leg.dispatched_at_ms,
        acknowledged_at_ms: leg.acknowledged_at_ms,
        filled_units: leg.filled_units,
        average_price: average(leg),
        fills: leg.fills.len(),
        status: leg.status().label(),
        rejection: leg.rejection.clone(),
    }
}

fn orders(record: &BoxRecord) -> Vec<Order> {
    let entry = record.legs.iter().map(|leg| order(BoxPhase::Entry, leg));
    let exit = record
        .exit
        .iter()
        .flat_map(|attempt| attempt.legs.iter().map(|leg| order(BoxPhase::Exit, leg)));
    let unwind = record
        .unwind
        .iter()
        .flat_map(|attempt| attempt.legs.iter())
        .filter(|leg| leg.intent.quantity_units > 0)
        .map(|leg| order(BoxPhase::Unwind, leg));
    entry.chain(exit).chain(unwind).collect()
}

fn role(leg: usize) -> &'static str {
    Role::ORDER.get(leg).map_or("leg ?", |role| role.label())
}

fn describe_leg(event: &Event) -> Option<String> {
    let described = match event {
        Event::Dispatched(record) => format!(
            "{} {} sent as {}",
            record.phase.label(),
            role(record.leg),
            record.correlation
        ),
        Event::Acknowledged(record) => format!(
            "{} {} acknowledged as {}",
            record.phase.label(),
            role(record.leg),
            record.broker_ref
        ),
        Event::Fill(record) => format!(
            "{} {} filled {} at {}",
            record.phase.label(),
            role(record.leg),
            record.quantity_units,
            price(record.price_units)
        ),
        Event::Rejected(record) => format!(
            "{} {} rejected: {}",
            record.phase.label(),
            role(record.leg),
            record.detail
        ),
        Event::Cancelled(record) => {
            format!("{} {} cancelled", record.phase.label(), role(record.leg))
        }
        _ => return None,
    };
    Some(described)
}

fn describe_box(event: &Event) -> String {
    match event {
        Event::EntryIntent(record) => format!(
            "{} {} {} {}/{} × {} at {} {}: expected net {} on {} gross, margin {} {}",
            record.direction.label(),
            record.symbol,
            record.expiry,
            price(record.lower_strike_units),
            price(record.upper_strike_units),
            record.quantity_units,
            order_type(record.order_type),
            if record.buy_first {
                "buys first"
            } else {
                "all at once"
            },
            rupees(record.expected_net_units),
            rupees(record.gross_edge_units),
            rupees(record.margin_units),
            record.margin_basis.label()
        ),
        Event::Established(record) => format!(
            "established: filled debit {}, charges {}, gross {}, net after fill {}",
            rupees(record.filled_debit_units),
            rupees(record.entry_charges_units),
            rupees(record.gross_edge_units),
            rupees(record.expected_net_units)
        ),
        Event::ExitIntent(record) => format!(
            "exit attempt {}: {} as {}, net {}, realisable {}",
            record.attempt,
            record.reason.label(),
            order_type(record.order_type),
            rupees(record.net_pnl_units),
            rupees(record.realisable_net_units)
        ),
        Event::Settled(record) => format!(
            "settled on {}: exit credit {}, charges {}, realised {}",
            record.reason.label(),
            rupees(record.exit_credit_units),
            rupees(record.charges_incurred_units),
            rupees(record.realised_net_units)
        ),
        Event::Aborted(record) => format!(
            "aborted: {}; residual {}, charges {}",
            record.detail,
            legs(&record.residual_units),
            rupees(record.charges_units)
        ),
        Event::UnwindIntent(record) => format!(
            "unwind attempt {}: reference credit {}",
            record.attempt,
            rupees(record.reference_credit_units)
        ),
        Event::Unwound(record) => format!(
            "unwind attempt {}: offset {}, residual {}, {}",
            record.attempt,
            legs(&record.offset_units),
            legs(&record.residual_units),
            record.realised_net_units.map_or_else(
                || "not flat yet".to_owned(),
                |net| format!("realised {}", rupees(net))
            )
        ),
        Event::Intervention(record) if record.exit_charges_units > 0 => format!(
            "needs intervention: {}; the exit legs that filled cost {} in charges",
            record.detail,
            rupees(record.exit_charges_units)
        ),
        Event::Intervention(record) => format!("needs intervention: {}", record.detail),
        leg => describe_leg(leg).unwrap_or_default(),
    }
}

pub(super) fn realised(steps: &[&Record]) -> Option<i128> {
    steps.iter().rev().find_map(|record| match &record.event {
        Event::Settled(settled) => Some(settled.realised_net_units),
        Event::Unwound(unwound) => unwound.realised_net_units,
        _ => None,
    })
}

fn entry_charges(record: &BoxRecord) -> Option<String> {
    (record.state != BoxState::Establishing).then(|| format_rupees(record.charges_incurred))
}

fn exit_charges(record: &BoxRecord) -> Option<String> {
    match &record.settled {
        Some(settled) => Money::from_units(settled.charges_incurred_units)
            .sub(record.charges_incurred)
            .map(format_rupees),
        None => (record.unwind_charges > Money::ZERO).then(|| format_rupees(record.unwind_charges)),
    }
}

fn cycle(record: &BoxRecord, journal: &[Record]) -> Cycle {
    let entry = &record.entry;
    let mine: Vec<&Record> = journal
        .iter()
        .filter(|candidate| candidate.event.intent() == entry.intent)
        .collect();
    let exit_reason = record
        .settled
        .as_ref()
        .map(|settled| settled.reason.label())
        .or_else(|| {
            record
                .exit
                .as_ref()
                .map(|attempt| attempt.intent.reason.label())
        });
    Cycle {
        intent: entry.intent.clone(),
        box_key: entry.box_key.clone(),
        mode: entry.mode.label(),
        symbol: entry.symbol.clone(),
        expiry: entry.expiry.clone(),
        direction: entry.direction.label(),
        lower_strike: price(entry.lower_strike_units),
        upper_strike: price(entry.upper_strike_units),
        quantity_units: entry.quantity_units,
        state: record.state.label(),
        opened_at_ms: record.opened_at_ms,
        established_at_ms: mine
            .iter()
            .find_map(|step| matches!(step.event, Event::Established(_)).then_some(step.at_ms)),
        closed_at_ms: record
            .resolved_at_ms
            .filter(|_| !record.state.holds_exposure()),
        expected_net: rupees(entry.expected_net_units),
        gross_edge: rupees(entry.gross_edge_units),
        margin: rupees(entry.margin_units),
        margin_basis: entry.margin_basis.label(),
        rate_card_version: entry.rate_card_version.clone(),
        profile_revision: entry.profile_revision,
        exit_reason,
        realised_net: realised(&mine).map(rupees),
        entry_charges: entry_charges(record),
        exit_charges: exit_charges(record),
        detail: record.detail.clone(),
        orders: orders(record),
        steps: mine
            .iter()
            .map(|step| Step {
                seq: step.seq,
                at_ms: step.at_ms,
                kind: step.event.label(),
                detail: describe_box(&step.event),
            })
            .collect(),
    }
}

pub(crate) fn cycles(journal: &[Record], book: &Book) -> Vec<Cycle> {
    book.iter().map(|record| cycle(record, journal)).collect()
}

#[cfg(test)]
#[path = "../../tests/collector/history.rs"]
mod tests;
