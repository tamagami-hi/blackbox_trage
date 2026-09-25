use serde::Serialize;
use serde_json::Value;

use crate::dhan_api::orders::updates::read_postback;

pub(crate) const PUBLISHED_POSTBACKS: usize = 200;
const PUBLISHED_BODY_CHARS: usize = 2_000;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Postback {
    pub(crate) received_at_ms: Option<i64>,
    pub(crate) source: Option<String>,
    pub(crate) bytes: usize,
    pub(crate) order_id: Option<String>,
    pub(crate) correlation_id: Option<String>,
    pub(crate) status: Option<String>,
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

fn row(line: &str) -> Postback {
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
    Postback {
        received_at_ms: envelope.get("received_at_ms").and_then(Value::as_i64),
        source: text(&envelope, "source"),
        bytes: body.len(),
        order_id: update.as_ref().map(|found| found.order_id.clone()),
        correlation_id: update.as_ref().and_then(|found| found.correlation.clone()),
        status: update.as_ref().and_then(|found| found.stated.text()),
        body: clipped(body),
        readable: serde_json::from_str::<Value>(body).is_ok_and(|fields| fields.is_object()),
    }
}

pub(crate) fn read(journal: &str) -> Postbacks {
    let lines: Vec<&str> = journal
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let rows: Vec<Postback> = lines.iter().map(|line| row(line)).collect();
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
