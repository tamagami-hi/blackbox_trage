use std::collections::BTreeMap;

use serde::Serialize;

use crate::box_arbitrage::execution::records::{BoxPhase, Event, Mode, Record};
use crate::common::depth::Side;
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Price, Quantity, format_rupees};
use crate::dhan::trades::{Charged, Trade};

pub(crate) const STT_TOLERANCE: Money = Money::from_rupees(1);
pub(crate) const HEAD_TOLERANCE: Money = Money::from_paise(1);
const PERCENT_DIGITS: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LiveOrder {
    pub(crate) order_id: String,
    pub(crate) side: Side,
    pub(crate) turnover: Money,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct HeadCheck {
    pub(crate) head: &'static str,
    pub(crate) engine: String,
    pub(crate) dhan: String,
    pub(crate) difference: String,
    pub(crate) matches: bool,
    pub(crate) implied: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ChargeCheck {
    pub(crate) day: String,
    pub(crate) checked_at_ms: i64,
    pub(crate) live_orders: usize,
    pub(crate) orders_compared: usize,
    pub(crate) orders_waiting: usize,
    pub(crate) heads: Vec<HeadCheck>,
    pub(crate) failure: Option<String>,
}

fn side_of(event: &Event, leg: usize) -> Option<Side> {
    let legs = match event {
        Event::EntryIntent(intent) => &intent.legs,
        Event::ExitIntent(intent) => &intent.legs,
        Event::UnwindIntent(intent) => &intent.legs,
        _ => return None,
    };
    legs.get(leg).map(|found| found.side)
}

const fn phase_of(event: &Event) -> Option<BoxPhase> {
    match event {
        Event::EntryIntent(_) => Some(BoxPhase::Entry),
        Event::ExitIntent(_) => Some(BoxPhase::Exit),
        Event::UnwindIntent(_) => Some(BoxPhase::Unwind),
        _ => None,
    }
}

pub(crate) fn day_orders(day: &str) -> Result<Vec<LiveOrder>, String> {
    let path = crate::box_arbitrage::execution::journal::journal_path(day);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(format!("the journal for {day} could not be read")),
    };
    let replayed = crate::box_arbitrage::execution::journal::replay(&bytes)
        .map_err(|damage| format!("the journal will not replay: {}", damage.describe()))?;
    Ok(live_orders(&replayed.records))
}

pub(crate) fn live_orders(records: &[Record]) -> Vec<LiveOrder> {
    let mut live: BTreeMap<&str, bool> = BTreeMap::new();
    let mut sides: BTreeMap<(&str, &str, usize), Side> = BTreeMap::new();
    let mut orders: BTreeMap<String, LiveOrder> = BTreeMap::new();
    for record in records {
        let event = &record.event;
        if let Event::EntryIntent(entry) = event {
            live.insert(entry.intent.as_str(), entry.mode == Mode::Live);
        }
        if let Some(phase) = phase_of(event) {
            for leg in 0..entry_legs(event) {
                if let Some(side) = side_of(event, leg) {
                    sides.insert((event.intent(), phase.label(), leg), side);
                }
            }
        }
        let Event::Fill(fill) = event else {
            continue;
        };
        if !live.get(fill.intent.as_str()).copied().unwrap_or(false) {
            continue;
        }
        let Some((order_id, _)) = fill.fill_id.split_once(':') else {
            continue;
        };
        let Some(side) = sides
            .get(&(fill.intent.as_str(), fill.phase.label(), fill.leg))
            .copied()
        else {
            continue;
        };
        let value = Price::from_units(fill.price_units)
            .zip(Quantity::from_units(fill.quantity_units))
            .and_then(|(price, quantity)| Money::of(price, quantity));
        let Some(value) = value else {
            continue;
        };
        let order = orders.entry(order_id.to_owned()).or_insert(LiveOrder {
            order_id: order_id.to_owned(),
            side,
            turnover: Money::ZERO,
        });
        order.turnover = order.turnover.add(value).unwrap_or(order.turnover);
    }
    orders.into_values().collect()
}

fn entry_legs(event: &Event) -> usize {
    match event {
        Event::EntryIntent(intent) => intent.legs.len(),
        Event::ExitIntent(intent) => intent.legs.len(),
        Event::UnwindIntent(intent) => intent.legs.len(),
        _ => 0,
    }
}

fn engine_charges(card: &RateCard, order: &LiveOrder) -> Option<Charged> {
    let charges = LegCharges::of(card, order.side, order.turnover)?;
    Some(Charged {
        brokerage: charges.brokerage,
        securities_transaction_tax: charges.securities_transaction_tax,
        exchange_transaction: charges.exchange_transaction,
        securities_board: charges.securities_board,
        stamp_duty: charges.stamp_duty,
        goods_and_services_tax: charges.goods_and_services_tax,
    })
}

fn percent(part: Money, whole: Money) -> Option<String> {
    let whole = whole.units();
    if whole == 0 {
        return None;
    }
    let ratio = part.units() as f64 / whole as f64 * 100.0;
    Some(format!("{ratio:.PERCENT_DIGITS$}%"))
}

struct Bases {
    turnover: Money,
    sold: Money,
    bought: Money,
    orders: i64,
}

fn head(
    name: &'static str,
    (engine, dhan): (Money, Money),
    tolerance: Money,
    implied: Option<String>,
) -> HeadCheck {
    let difference = dhan.sub(engine).unwrap_or(Money::ZERO);
    let matches = difference.units().abs() <= tolerance.units();
    HeadCheck {
        head: name,
        engine: format_rupees(engine),
        dhan: format_rupees(dhan),
        difference: format_rupees(difference),
        matches,
        implied: (!matches).then_some(implied).flatten(),
    }
}

fn heads(engine: Charged, dhan: Charged, bases: &Bases) -> Vec<HeadCheck> {
    let gst_base = dhan
        .brokerage
        .add(dhan.exchange_transaction)
        .and_then(|sum| sum.add(dhan.securities_board))
        .unwrap_or(Money::ZERO);
    let per_order = (bases.orders > 0).then(|| {
        format!(
            "{} an order",
            format_rupees(Money::from_units(
                dhan.brokerage.units() / i128::from(bases.orders)
            ))
        )
    });
    vec![
        head(
            "brokerage",
            (engine.brokerage, dhan.brokerage),
            HEAD_TOLERANCE,
            per_order,
        ),
        head(
            "securities transaction tax",
            (
                engine.securities_transaction_tax,
                dhan.securities_transaction_tax,
            ),
            STT_TOLERANCE,
            percent(dhan.securities_transaction_tax, bases.sold)
                .map(|rate| format!("{rate} of sales")),
        ),
        head(
            "exchange transaction charge, IPFT inside",
            (engine.exchange_transaction, dhan.exchange_transaction),
            HEAD_TOLERANCE,
            percent(dhan.exchange_transaction, bases.turnover)
                .map(|rate| format!("{rate} of turnover")),
        ),
        head(
            "SEBI turnover fee",
            (engine.securities_board, dhan.securities_board),
            HEAD_TOLERANCE,
            percent(dhan.securities_board, bases.turnover)
                .map(|rate| format!("{rate} of turnover")),
        ),
        head(
            "stamp duty",
            (engine.stamp_duty, dhan.stamp_duty),
            HEAD_TOLERANCE,
            percent(dhan.stamp_duty, bases.bought).map(|rate| format!("{rate} of purchases")),
        ),
        head(
            "GST",
            (engine.goods_and_services_tax, dhan.goods_and_services_tax),
            HEAD_TOLERANCE,
            percent(dhan.goods_and_services_tax, gst_base)
                .map(|rate| format!("{rate} of brokerage, exchange and SEBI")),
        ),
    ]
}

pub(crate) fn reconcile(
    day: &str,
    checked_at_ms: i64,
    orders: &[LiveOrder],
    trades: &[Trade],
    card: &RateCard,
) -> ChargeCheck {
    let mut by_order: BTreeMap<&str, Charged> = BTreeMap::new();
    for trade in trades {
        let summed = by_order.entry(trade.order_id.as_str()).or_default();
        *summed = summed.plus(trade.charged).unwrap_or(*summed);
    }
    let mut engine = Charged::default();
    let mut dhan = Charged::default();
    let mut bases = Bases {
        turnover: Money::ZERO,
        sold: Money::ZERO,
        bought: Money::ZERO,
        orders: 0,
    };
    let mut waiting = 0;
    for order in orders {
        let Some(charged) = by_order.get(order.order_id.as_str()) else {
            waiting += 1;
            continue;
        };
        let Some(priced) = engine_charges(card, order) else {
            continue;
        };
        engine = engine.plus(priced).unwrap_or(engine);
        dhan = dhan.plus(*charged).unwrap_or(dhan);
        bases.orders += 1;
        bases.turnover = bases.turnover.add(order.turnover).unwrap_or(bases.turnover);
        match order.side {
            Side::Sell => bases.sold = bases.sold.add(order.turnover).unwrap_or(bases.sold),
            Side::Buy => bases.bought = bases.bought.add(order.turnover).unwrap_or(bases.bought),
        }
    }
    ChargeCheck {
        day: day.to_owned(),
        checked_at_ms,
        live_orders: orders.len(),
        orders_compared: usize::try_from(bases.orders).unwrap_or(usize::MAX),
        orders_waiting: waiting,
        heads: if bases.orders > 0 {
            heads(engine, dhan, &bases)
        } else {
            Vec::new()
        },
        failure: None,
    }
}

#[cfg(test)]
#[path = "../../tests/collector/charges.rs"]
mod tests;
