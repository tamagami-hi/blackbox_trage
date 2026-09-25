use serde_json::Value;

use super::reply::{Stated, clip, text_of};
use crate::strategy::money::PRICE_UNITS_PER_RUPEE;

const PRICE_DECIMALS: usize = 5;

const POSTBACK_ORDER_KEYS: [&str; 2] = ["orderId", "order_id"];
const POSTBACK_CORRELATION_KEYS: [&str; 2] = ["correlationId", "correlation_id"];
const POSTBACK_STATUS_KEYS: [&str; 2] = ["orderStatus", "order_status"];
const POSTBACK_QUANTITY_KEYS: [&str; 1] = ["quantity"];
const POSTBACK_FILLED_KEYS: [&str; 2] = ["filled_qty", "filledQty"];
const POSTBACK_CODE_KEYS: [&str; 1] = ["omsErrorCode"];
const POSTBACK_REASON_KEYS: [&str; 1] = ["omsErrorDescription"];

const STREAM_ORDER_ALERT: &str = "order_alert";
const STREAM_ORDER_KEYS: [&str; 2] = ["orderNo", "OrderNo"];
const STREAM_CORRELATION_KEYS: [&str; 2] = ["correlationId", "CorrelationId"];
const STREAM_STATUS_KEYS: [&str; 2] = ["status", "Status"];
const STREAM_QUANTITY_KEYS: [&str; 2] = ["quantity", "Quantity"];
const STREAM_FILLED_KEYS: [&str; 2] = ["tradedQty", "TradedQty"];
const STREAM_AVERAGE_KEYS: [&str; 2] = ["avgTradedPrice", "AvgTradedPrice"];
const STREAM_REASON_KEYS: [&str; 2] = ["reasonDescription", "ReasonDescription"];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Source {
    Stream,
    Postback,
    Read,
}

impl Source {
    pub(crate) const COUNT: usize = 3;

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Stream => "order stream",
            Self::Postback => "postback",
            Self::Read => "order read",
        }
    }

    pub(crate) const fn slot(self) -> usize {
        match self {
            Self::Stream => 0,
            Self::Postback => 1,
            Self::Read => 2,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Streamed {
    Update(Box<OrderUpdate>),
    Other,
    Unreadable(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OrderUpdate {
    pub(crate) source: Source,
    pub(crate) order_id: String,
    pub(crate) correlation: Option<String>,
    pub(crate) stated: Stated,
    pub(crate) quantity_units: Option<u32>,
    pub(crate) filled_units: Option<u32>,
    pub(crate) average_price_units: Option<i64>,
    pub(crate) reason_code: Option<String>,
    pub(crate) reason: Option<String>,
}

impl OrderUpdate {
    pub(crate) fn describe(&self) -> String {
        let mut line = format!(
            "order {} {} from the {}: {}, {} of {} filled",
            self.order_id,
            self.correlation.as_deref().map_or_else(
                || "with no correlation id".to_owned(),
                |tag| format!("as {tag}")
            ),
            self.source.label(),
            self.stated.describe(),
            units(self.filled_units),
            units(self.quantity_units)
        );
        if let Some(average) = self.average_price_units {
            line.push_str(&format!(" at an average of {average} price units"));
        }
        if let Some(reason) = self.reason_text() {
            line.push_str(&format!(", {reason}"));
        }
        line
    }

    pub(crate) fn reason_text(&self) -> Option<String> {
        match (&self.reason_code, &self.reason) {
            (Some(code), Some(reason)) => Some(format!("{code}: {reason}")),
            (Some(only), None) | (None, Some(only)) => Some(only.clone()),
            (None, None) => None,
        }
    }
}

pub(crate) fn price_units(text: &str) -> Option<i64> {
    let text = text.trim();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty()
        || !whole.bytes().all(|found| found.is_ascii_digit())
        || !fraction.bytes().all(|found| found.is_ascii_digit())
    {
        return None;
    }
    let (kept, beyond) = fraction.split_at(fraction.len().min(PRICE_DECIMALS));
    if beyond.bytes().any(|found| found != b'0') {
        return None;
    }
    let scale = i64::try_from(PRICE_UNITS_PER_RUPEE).ok()?;
    let mut fraction_units: i64 = if kept.is_empty() {
        0
    } else {
        kept.parse().ok()?
    };
    for _ in kept.len()..PRICE_DECIMALS {
        fraction_units = fraction_units.checked_mul(10)?;
    }
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(scale)?
        .checked_add(fraction_units)
}

pub(crate) fn read_postback(body: &str) -> Option<OrderUpdate> {
    let fields = serde_json::from_str::<Value>(body).ok()?;
    if !fields.is_object() {
        return None;
    }
    Some(OrderUpdate {
        source: Source::Postback,
        order_id: present(&fields, &POSTBACK_ORDER_KEYS)?,
        correlation: present(&fields, &POSTBACK_CORRELATION_KEYS),
        stated: Stated::of(present(&fields, &POSTBACK_STATUS_KEYS)),
        quantity_units: count_of(&fields, &POSTBACK_QUANTITY_KEYS),
        filled_units: count_of(&fields, &POSTBACK_FILLED_KEYS),
        average_price_units: None,
        reason_code: present(&fields, &POSTBACK_CODE_KEYS),
        reason: present(&fields, &POSTBACK_REASON_KEYS),
    })
}

pub(crate) fn read_stream(message: &str) -> Streamed {
    let Ok(envelope) = serde_json::from_str::<Value>(message) else {
        return Streamed::Unreadable(clip(message));
    };
    if envelope.get("Type").and_then(Value::as_str) != Some(STREAM_ORDER_ALERT) {
        return Streamed::Other;
    }
    let Some(fields) = envelope.get("Data").filter(|data| data.is_object()) else {
        return Streamed::Unreadable(clip(message));
    };
    let Some(order_id) = present(fields, &STREAM_ORDER_KEYS) else {
        return Streamed::Unreadable(clip(message));
    };
    Streamed::Update(Box::new(OrderUpdate {
        source: Source::Stream,
        order_id,
        correlation: present(fields, &STREAM_CORRELATION_KEYS),
        stated: Stated::of(present(fields, &STREAM_STATUS_KEYS)),
        quantity_units: count_of(fields, &STREAM_QUANTITY_KEYS),
        filled_units: count_of(fields, &STREAM_FILLED_KEYS),
        average_price_units: present(fields, &STREAM_AVERAGE_KEYS)
            .and_then(|text| price_units(&text)),
        reason_code: None,
        reason: present(fields, &STREAM_REASON_KEYS),
    }))
}

pub(crate) fn present(fields: &Value, keys: &[&str]) -> Option<String> {
    text_of(fields, keys).filter(|found| !found.is_empty())
}

pub(super) fn count_of(fields: &Value, keys: &[&str]) -> Option<u32> {
    text_of(fields, keys)?.trim().parse::<u32>().ok()
}

pub(super) fn units(found: Option<u32>) -> String {
    found.map_or_else(|| "unstated".to_owned(), |units| units.to_string())
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/orders/updates.rs"]
mod tests;
