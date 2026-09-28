use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;

use super::dhan_rest_polls::API_BASE;
use super::feed_packets::{Depth, DepthSide};
use super::instruments::master::to_price_units;
use super::instruments::segments::ExchangeSegment;
use super::rate_limit::Refusal;

pub(crate) const MAX_CONTRACTS_PER_QUOTE: usize = 1_000;
pub(crate) const MAX_BOXES_PER_QUOTE: usize = 250;
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const CLIPPED_REPLY_CHARS: usize = 160;

pub(crate) struct QuoteAsk<'call> {
    pub(crate) client: &'call Client,
    pub(crate) client_id: &'call str,
    pub(crate) access_token: &'call str,
    pub(crate) segment: ExchangeSegment,
    pub(crate) timeout: Duration,
}

#[derive(Deserialize)]
struct Envelope {
    status: String,
    #[serde(default)]
    data: BTreeMap<String, BTreeMap<String, Row>>,
}

#[derive(Deserialize)]
struct Row {
    #[serde(default)]
    depth: Option<Sides>,
}

#[derive(Deserialize)]
struct Sides {
    #[serde(default)]
    buy: Vec<Level>,
    #[serde(default)]
    sell: Vec<Level>,
}

#[derive(Deserialize)]
struct Level {
    #[serde(default)]
    quantity: u32,
    #[serde(default)]
    orders: u16,
    #[serde(default)]
    price: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Quotes {
    pub(crate) read: BTreeMap<i32, Depth>,
    pub(crate) unusable: BTreeMap<i32, String>,
}

impl Quotes {
    pub(crate) fn why_not(&self, id: i32) -> String {
        match self.unusable.get(&id) {
            Some(reason) => format!("Dhan's book for {id} {reason}"),
            None => format!("Dhan's quote left out {id}"),
        }
    }
}

pub(crate) async fn depths(ask: &QuoteAsk<'_>, security_ids: &[i32]) -> Result<Quotes, Refusal> {
    if security_ids.len() > MAX_CONTRACTS_PER_QUOTE {
        return Err(Refusal::Failed(format!(
            "{} contracts exceeds the {MAX_CONTRACTS_PER_QUOTE} Dhan quotes in one request",
            security_ids.len()
        )));
    }
    let body = BTreeMap::from([(ask.segment.as_str(), security_ids.to_vec())]);
    let response = ask
        .client
        .post(format!("{API_BASE}/marketfeed/quote"))
        .timeout(ask.timeout)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("access-token", ask.access_token)
        .header("client-id", ask.client_id)
        .json(&body)
        .send()
        .await
        .map_err(|error| Refusal::Failed(format!("the Dhan quote request failed: {error}")))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| Refusal::Failed(format!("could not read Dhan's quote: {error}")))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(Refusal::Failed(
            "Dhan's quote exceeded the size limit".to_owned(),
        ));
    }
    if !status.is_success() {
        let clipped: String = String::from_utf8_lossy(&bytes)
            .chars()
            .take(CLIPPED_REPLY_CHARS)
            .collect();
        return Err(Refusal::of_status(
            status,
            format!("Dhan's quote answered HTTP {status}: {clipped}"),
        ));
    }
    parse(&bytes, ask.segment, security_ids).map_err(Refusal::Failed)
}

pub(crate) fn parse(
    bytes: &[u8],
    segment: ExchangeSegment,
    security_ids: &[i32],
) -> Result<Quotes, String> {
    let envelope: Envelope =
        serde_json::from_slice(bytes).map_err(|_| "could not decode Dhan's quote".to_owned())?;
    if envelope.status != "success" {
        return Err(format!("Dhan's quote returned status {}", envelope.status));
    }
    let rows = envelope
        .data
        .get(segment.as_str())
        .ok_or_else(|| format!("Dhan's quote carried no {} rows", segment.as_str()))?;
    let mut quotes = Quotes::default();
    for id in security_ids {
        let Some(sides) = rows.get(&id.to_string()).and_then(|row| row.depth.as_ref()) else {
            continue;
        };
        match depth_of(sides) {
            Ok(depth) => {
                quotes.read.insert(*id, depth);
            }
            Err(reason) => {
                quotes.unusable.insert(*id, reason);
            }
        }
    }
    Ok(quotes)
}

fn depth_of(sides: &Sides) -> Result<Depth, String> {
    let mut depth = Depth::default();
    for (at, level) in depth.iter_mut().enumerate() {
        level.bid = side_of(sides.buy.get(at))?;
        level.ask = side_of(sides.sell.get(at))?;
    }
    if !ordered(&depth) {
        return Err("is out of price order".to_owned());
    }
    Ok(depth)
}

fn side_of(level: Option<&Level>) -> Result<DepthSide, String> {
    let Some(level) = level.filter(|level| level.quantity > 0 && level.price > 0.0) else {
        return Ok(DepthSide::default());
    };
    let price_units = to_price_units(level.price)
        .ok_or_else(|| format!("has an unusable price {}", level.price))?;
    Ok(DepthSide {
        price_units: Some(price_units),
        quantity: level.quantity,
        orders: level.orders,
    })
}

fn ordered(depth: &Depth) -> bool {
    let bids: Vec<i64> = depth
        .iter()
        .filter_map(|level| level.bid.price_units)
        .collect();
    let asks: Vec<i64> = depth
        .iter()
        .filter_map(|level| level.ask.price_units)
        .collect();
    bids.windows(2).all(|pair| pair[0] > pair[1]) && asks.windows(2).all(|pair| pair[0] < pair[1])
}

#[cfg(test)]
#[path = "../../tests/dhan/quotes.rs"]
mod tests;
