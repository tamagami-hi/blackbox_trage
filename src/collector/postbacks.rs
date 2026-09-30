use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::dhan::orders::updates::read_postback;

pub(crate) const PUBLISHED_POSTBACKS: usize = 200;
const PUBLISHED_BODY_CHARS: usize = 2_000;
const CONTRACT_KEYS: [&str; 4] = [
    "tradingSymbol",
    "drvStrikePrice",
    "drvOptionType",
    "drvExpiryDate",
];

pub(crate) type Legs = BTreeMap<String, DispatchedLeg>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DispatchedLeg {
    pub(crate) intent: String,
    pub(crate) leg: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Postback {
    pub(crate) received_at_ms: Option<i64>,
    pub(crate) source: Option<String>,
    pub(crate) bytes: usize,
    pub(crate) order_id: Option<String>,
    pub(crate) correlation_id: Option<String>,
    pub(crate) status: Option<String>,
    pub(crate) box_intent: Option<String>,
    pub(crate) leg: Option<String>,
    pub(crate) contract: Option<String>,
    pub(crate) side: Option<String>,
    pub(crate) quantity: Option<String>,
    pub(crate) filled: Option<String>,
    pub(crate) price: Option<String>,
    pub(crate) average: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) body: String,
    pub(crate) readable: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Postbacks {
    pub(crate) total: usize,
    pub(crate) unreadable: usize,
    pub(crate) rows: Vec<Postback>,
}

fn text(fields: &Value, key: &str) -> Option<String> {
    match fields.get(key)? {
        Value::String(value) if !value.is_empty() => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn clipped(body: &str) -> String {
    match body.char_indices().nth(PUBLISHED_BODY_CHARS) {
        Some((at, _)) => format!("{}…", &body[..at]),
        None => body.to_owned(),
    }
}

fn contract_of(fields: &Value) -> Option<String> {
    let parts: Vec<String> = CONTRACT_KEYS
        .iter()
        .filter_map(|key| text(fields, key))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn row(line: &str, legs: &Legs) -> Postback {
    let Ok(envelope) = serde_json::from_str::<Value>(line) else {
        return Postback {
            bytes: line.len(),
            body: clipped(line),
            ..Postback::default()
        };
    };
    let body = envelope
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let update = read_postback(body);
    let fields = serde_json::from_str::<Value>(body)
        .ok()
        .filter(Value::is_object)
        .unwrap_or(Value::Null);
    let correlation_id = update.as_ref().and_then(|found| found.correlation.clone());
    let dispatched = correlation_id.as_ref().and_then(|id| legs.get(id));
    Postback {
        received_at_ms: envelope.get("received_at_ms").and_then(Value::as_i64),
        source: text(&envelope, "source"),
        bytes: body.len(),
        order_id: update.as_ref().map(|found| found.order_id.clone()),
        status: update.as_ref().and_then(|found| found.stated.text()),
        box_intent: dispatched.map(|found| found.intent.clone()),
        leg: dispatched.map(|found| found.leg.clone()),
        correlation_id,
        contract: contract_of(&fields),
        side: text(&fields, "transactionType"),
        quantity: text(&fields, "quantity"),
        filled: text(&fields, "filled_qty"),
        price: text(&fields, "price"),
        average: text(&fields, "averageTradedPrice"),
        error: text(&fields, "omsErrorDescription"),
        body: clipped(body),
        readable: fields.is_object(),
    }
}

pub(crate) fn read(journal: &str, legs: &Legs) -> Postbacks {
    let lines: Vec<&str> = journal
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let rows: Vec<Postback> = lines.iter().map(|line| row(line, legs)).collect();
    let unreadable = rows.iter().filter(|entry| !entry.readable).count();
    let skip = rows.len().saturating_sub(PUBLISHED_POSTBACKS);
    Postbacks {
        total: rows.len(),
        unreadable,
        rows: rows.into_iter().skip(skip).rev().collect(),
    }
}

#[cfg(test)]
#[path = "../../tests/collector/postbacks.rs"]
mod tests;
