use std::time::Duration;

use reqwest::Client;
use serde::Serialize;

use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Direction, Role};
use crate::common::depth::Side;
use crate::common::money::{Money, PRICE_UNITS_PER_RUPEE};
use crate::control::profiles::ProductKind;
use crate::dhan::dhan_rest_polls::API_BASE;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::rate_limit::Refusal;

const HTTP_TIMEOUT_SECONDS: u64 = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MarginKey {
    pub(crate) contract_ids: [i32; BOX_LEGS],
    pub(crate) direction: Direction,
    pub(crate) quantity: u32,
    pub(crate) product: ProductKind,
    pub(crate) limit_units: [i64; BOX_LEGS],
}
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const CLIPPED_REPLY_CHARS: usize = 160;

#[derive(Debug, Serialize)]
pub(crate) struct LegRequest {
    #[serde(rename = "exchangeSegment")]
    pub(crate) exchange_segment: &'static str,
    #[serde(rename = "transactionType")]
    pub(crate) transaction_type: &'static str,
    #[serde(rename = "productType")]
    pub(crate) product_type: &'static str,
    #[serde(rename = "securityId")]
    pub(crate) security_id: String,
    pub(crate) quantity: u32,
    pub(crate) price: f64,
}

#[derive(Debug, Serialize)]
pub(crate) struct MultiMarginRequest {
    #[serde(rename = "dhanClientId")]
    pub(crate) dhan_client_id: String,
    #[serde(rename = "includePosition")]
    pub(crate) include_position: bool,
    #[serde(rename = "includeOrder")]
    pub(crate) include_order: bool,
    #[serde(rename = "scripList")]
    pub(crate) scrip_list: Vec<LegRequest>,
}

const TOTAL_KEYS: [&str; 3] = ["total_margin", "totalMargin", "totalMarginRequired"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Holding {
    Alone,
    WithPositionsAndOrders,
}

pub(crate) fn build_request(
    client_id: &str,
    key: &MarginKey,
    segment: ExchangeSegment,
    holding: Holding,
) -> MultiMarginRequest {
    let product_type = key.product.wire();
    let legs = Role::ORDER
        .into_iter()
        .enumerate()
        .map(|(at, role)| LegRequest {
            exchange_segment: segment.as_str(),
            transaction_type: match role.entry_side(key.direction) {
                Side::Buy => "BUY",
                Side::Sell => "SELL",
            },
            product_type,
            security_id: key.contract_ids[at].to_string(),
            price: rupees(key.limit_units[at]),
            quantity: key.quantity,
        })
        .collect();

    let with_book = holding == Holding::WithPositionsAndOrders;
    MultiMarginRequest {
        dhan_client_id: client_id.to_owned(),
        include_position: with_book,
        include_order: with_book,
        scrip_list: legs,
    }
}

pub(crate) fn read_total(body: &str) -> Result<Money, String> {
    let parsed: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| format!("the margin response could not be read: {error}"))?;
    let Some((key, found)) = TOTAL_KEYS
        .iter()
        .find_map(|key| parsed.get(*key).map(|found| (*key, found)))
    else {
        return Err("the margin response carried no total".to_owned());
    };
    let total = match found {
        serde_json::Value::Number(number) => number
            .as_f64()
            .ok_or_else(|| format!("{key} {number} is not a number this can read"))?,
        serde_json::Value::String(text) => text.trim().parse::<f64>().map_err(|_| {
            format!(
                "{key} {text:?} is a string that does not read as a number",
                text = text.chars().take(40).collect::<String>()
            )
        })?,
        other => return Err(format!("{key} is {other}, which is not a margin total")),
    };
    if !total.is_finite() || total <= 0.0 {
        return Err(format!(
            "the margin total {total} is not a usable requirement"
        ));
    }
    let paise = (total * 100.0).round();
    if paise > (i64::MAX / 1_000) as f64 {
        return Err("the margin total does not fit the money type".to_owned());
    }
    Ok(Money::from_paise(paise as i64))
}

pub(crate) struct Asking<'parts> {
    pub(crate) client: &'parts Client,
    pub(crate) client_id: &'parts str,
    pub(crate) access_token: &'parts str,
    pub(crate) segment: ExchangeSegment,
    pub(crate) holding: Holding,
    pub(crate) timeout: Duration,
}

pub(crate) const ROTATION_TIMEOUT: Duration = Duration::from_secs(HTTP_TIMEOUT_SECONDS);

pub(crate) async fn fetch(asking: &Asking<'_>, key: &MarginKey) -> Result<Money, Refusal> {
    let Asking {
        client,
        client_id,
        access_token,
        segment,
        holding,
        timeout,
    } = asking;
    let request = build_request(client_id, key, *segment, *holding);
    let response = client
        .post(format!("{API_BASE}/margincalculator/multi"))
        .timeout(*timeout)
        .header("access-token", *access_token)
        .header("client-id", *client_id)
        .json(&request)
        .send()
        .await
        .map_err(|error| Refusal::Failed(format!("the margin request failed: {error}")))?;

    let status = response.status();
    let body = response.text().await.map_err(|error| {
        Refusal::Failed(format!("the margin response could not be read: {error}"))
    })?;
    if body.len() > MAX_RESPONSE_BYTES {
        return Err(Refusal::Failed(
            "the margin response was larger than expected".to_owned(),
        ));
    }
    if !status.is_success() {
        let clipped: String = body.chars().take(CLIPPED_REPLY_CHARS).collect();
        return Err(Refusal::of_status(
            status,
            format!("the margin request answered HTTP {status}: {clipped}"),
        ));
    }
    read_total(&body).map_err(Refusal::Failed)
}

fn rupees(price_units: i64) -> f64 {
    price_units as f64 / PRICE_UNITS_PER_RUPEE as f64
}

#[cfg(test)]
#[path = "../../tests/dhan/margin_calculator.rs"]
mod tests;
