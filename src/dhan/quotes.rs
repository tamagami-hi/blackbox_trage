use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;

use super::dhan_rest_polls::API_BASE;
use super::feed_packets::{Depth, DepthSide};
use super::instruments::master::{security_id_of, to_price_units};
use super::instruments::segments::ExchangeSegment;
use super::instruments::subscription::Subscription;

pub(crate) const MAX_CONTRACTS_PER_QUOTE: usize = 1_000;
pub(crate) const MAX_BOXES_PER_QUOTE: usize = 250;
pub(crate) const QUOTED_SEGMENT: ExchangeSegment = ExchangeSegment::NseFno;
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const CLIPPED_REPLY_CHARS: usize = 160;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Unread {
    Throttled(String),
    NoAnswer(String),
    Denied(String),
    Refused(String),
}

pub(crate) fn unread_of_status(status: reqwest::StatusCode, detail: String) -> Unread {
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        Unread::Throttled(detail)
    } else if super::rate_limit::denies_account(status, &detail) {
        Unread::Denied(detail)
    } else {
        Unread::Refused(detail)
    }
}

pub(crate) struct QuoteAsk<'call> {
    pub(crate) client: &'call Client,
    pub(crate) client_id: &'call str,
    pub(crate) access_token: &'call str,
    pub(crate) timeout: Duration,
}

#[derive(Deserialize)]
struct Envelope {
    status: String,
    #[serde(default)]
    data: Data,
}

#[derive(Default, Deserialize)]
struct Data {
    #[serde(rename = "NSE_FNO", default)]
    orders: Option<BTreeMap<String, Row>>,
    #[serde(flatten)]
    others: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Row {
    #[serde(default)]
    depth: Option<Sides>,
    #[serde(default)]
    last_price: Option<f64>,
    #[serde(default)]
    last_trade_time: Option<String>,
    #[serde(default)]
    volume: Option<u64>,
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Traded {
    pub(crate) last_price_units: Option<i64>,
    pub(crate) last_trade_at_s: Option<i64>,
    pub(crate) volume: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Quotes {
    pub(crate) read: BTreeMap<i32, Depth>,
    pub(crate) traded: BTreeMap<i32, Traded>,
    pub(crate) unusable: BTreeMap<i32, String>,
    pub(crate) spots: BTreeMap<Subscription, i64>,
    pub(crate) at_ms: Option<i64>,
}

impl Quotes {
    pub(crate) fn why_not(&self, id: i32) -> String {
        match self.unusable.get(&id) {
            Some(reason) => format!("Dhan's book for {id} {reason}"),
            None => format!("Dhan's quote left out {id}"),
        }
    }
}

pub(crate) fn body(
    security_ids: &[i32],
    spots: &[Subscription],
) -> BTreeMap<&'static str, Vec<i64>> {
    let mut grouped: BTreeMap<&'static str, Vec<i64>> = BTreeMap::new();
    if !security_ids.is_empty() {
        grouped.insert(
            QUOTED_SEGMENT.as_str(),
            security_ids.iter().copied().map(i64::from).collect(),
        );
    }
    for spot in spots {
        if let Some(id) = security_id_of(&spot.security_id) {
            grouped
                .entry(spot.segment.as_str())
                .or_default()
                .push(i64::from(id));
        }
    }
    grouped
}

pub(crate) async fn depths(
    ask: &QuoteAsk<'_>,
    security_ids: &[i32],
    spots: &[Subscription],
) -> Result<Quotes, Unread> {
    let asked = security_ids.len() + spots.len();
    if asked > MAX_CONTRACTS_PER_QUOTE {
        return Err(Unread::NoAnswer(format!(
            "{asked} instruments exceeds the {MAX_CONTRACTS_PER_QUOTE} Dhan quotes in one \
             request, so nothing was sent"
        )));
    }
    let body = body(security_ids, spots);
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
        .map_err(|error| Unread::NoAnswer(format!("the Dhan quote request failed: {error}")))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| Unread::NoAnswer(format!("could not read Dhan's quote: {error}")))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(Unread::Refused(
            "Dhan's quote exceeded the size limit".to_owned(),
        ));
    }
    if !status.is_success() {
        let clipped: String = String::from_utf8_lossy(&bytes)
            .chars()
            .take(CLIPPED_REPLY_CHARS)
            .collect();
        return Err(unread_of_status(
            status,
            format!("Dhan's quote answered HTTP {status}: {clipped}"),
        ));
    }
    let mut quotes = parse(&bytes, security_ids, spots).map_err(Unread::Refused)?;
    quotes.at_ms = Some(crate::server::state::now_millis());
    Ok(quotes)
}

pub(crate) fn parse(
    bytes: &[u8],
    security_ids: &[i32],
    spots: &[Subscription],
) -> Result<Quotes, String> {
    let envelope: Envelope =
        serde_json::from_slice(bytes).map_err(|_| "could not decode Dhan's quote".to_owned())?;
    if envelope.status != "success" {
        return Err(format!("Dhan's quote returned status {}", envelope.status));
    }
    let mut quotes = Quotes {
        spots: spot_prices(&envelope.data.others, spots),
        ..Quotes::default()
    };
    if security_ids.is_empty() {
        return Ok(quotes);
    }
    let rows = envelope
        .data
        .orders
        .as_ref()
        .ok_or_else(|| format!("Dhan's quote carried no {} rows", QUOTED_SEGMENT.as_str()))?;
    for id in security_ids {
        let Some(row) = rows.get(&id.to_string()) else {
            continue;
        };
        quotes.traded.insert(*id, traded_of(row));
        let Some(sides) = row.depth.as_ref() else {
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

fn spot_prices(
    segments: &BTreeMap<String, serde_json::Value>,
    spots: &[Subscription],
) -> BTreeMap<Subscription, i64> {
    spots
        .iter()
        .filter_map(|spot| {
            let price = segments
                .get(spot.segment.as_str())?
                .get(spot.security_id.as_str())?
                .get("last_price")?
                .as_f64()?;
            to_price_units(price).map(|units| (spot.clone(), units))
        })
        .collect()
}

fn traded_of(row: &Row) -> Traded {
    Traded {
        last_price_units: row
            .last_price
            .filter(|price| *price > 0.0)
            .and_then(to_price_units),
        last_trade_at_s: row.last_trade_time.as_deref().and_then(trade_time_of),
        volume: row.volume,
    }
}

const FIRST_TRADING_YEAR: i64 = 2000;

pub(crate) fn trade_time_of(text: &str) -> Option<i64> {
    let (date, time) = text.trim().split_once(' ')?;
    let mut date = date.split('/');
    let (day, month, year) = (date.next()?, date.next()?, date.next()?);
    if date.next().is_some() || year.parse::<i64>().ok()? < FIRST_TRADING_YEAR {
        return None;
    }
    let mut clock = time.split(':').map(str::parse::<i64>);
    let (hours, minutes, seconds) = (
        clock.next()?.ok()?,
        clock.next()?.ok()?,
        clock.next()?.ok()?,
    );
    if clock.next().is_some() || hours > 23 || minutes > 59 || seconds > 59 {
        return None;
    }
    let began_ms = crate::market::clock::day_began_ms(&format!("{year}-{month}-{day}")).ok()?;
    Some(began_ms / 1_000 + hours * 3_600 + minutes * 60 + seconds)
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
