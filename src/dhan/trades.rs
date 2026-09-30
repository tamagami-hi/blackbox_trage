use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use super::dhan_rest_polls::API_BASE;
use super::funds::money_of;
use super::orders::updates::present;
use super::pacing::{Bucket, Pacer, Priority};
use super::rate_limit::Refusal;
use crate::common::money::Money;

pub(crate) const TRADE_HISTORY_UNVERIFIED: &str = "/trades";
pub(crate) const MAX_PAGES: u32 = 50;
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const ORDER_KEYS: [&str; 1] = ["orderId"];
const BROKERAGE_KEYS: [&str; 1] = ["brokerageCharges"];
const STT_KEYS: [&str; 1] = ["stt"];
const EXCHANGE_KEYS: [&str; 1] = ["exchangeTransactionCharges"];
const SEBI_KEYS: [&str; 1] = ["sebiTax"];
const STAMP_KEYS: [&str; 1] = ["stampDuty"];
const GST_KEYS: [&str; 1] = ["serviceTax"];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Charged {
    pub(crate) brokerage: Money,
    pub(crate) securities_transaction_tax: Money,
    pub(crate) exchange_transaction: Money,
    pub(crate) securities_board: Money,
    pub(crate) stamp_duty: Money,
    pub(crate) goods_and_services_tax: Money,
}

impl Charged {
    pub(crate) fn plus(self, other: Self) -> Option<Self> {
        Some(Self {
            brokerage: self.brokerage.add(other.brokerage)?,
            securities_transaction_tax: self
                .securities_transaction_tax
                .add(other.securities_transaction_tax)?,
            exchange_transaction: self.exchange_transaction.add(other.exchange_transaction)?,
            securities_board: self.securities_board.add(other.securities_board)?,
            stamp_duty: self.stamp_duty.add(other.stamp_duty)?,
            goods_and_services_tax: self
                .goods_and_services_tax
                .add(other.goods_and_services_tax)?,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Trade {
    pub(crate) order_id: String,
    pub(crate) charged: Charged,
}

fn charge(row: &Value, keys: &[&str]) -> Money {
    present(row, keys)
        .and_then(|text| money_of(&text))
        .unwrap_or(Money::ZERO)
}

fn trade(row: &Value) -> Option<Trade> {
    Some(Trade {
        order_id: present(row, &ORDER_KEYS)?,
        charged: Charged {
            brokerage: charge(row, &BROKERAGE_KEYS),
            securities_transaction_tax: charge(row, &STT_KEYS),
            exchange_transaction: charge(row, &EXCHANGE_KEYS),
            securities_board: charge(row, &SEBI_KEYS),
            stamp_duty: charge(row, &STAMP_KEYS),
            goods_and_services_tax: charge(row, &GST_KEYS),
        },
    })
}

pub(crate) fn read_trades(http_status: u16, body: &str) -> Result<Vec<Trade>, String> {
    if !(200..300).contains(&http_status) {
        return Err(format!("HTTP {http_status} refused the trade history read"));
    }
    let parsed = serde_json::from_str::<Value>(body)
        .map_err(|_| format!("HTTP {http_status} answered with no readable trade history"))?;
    let rows = match &parsed {
        Value::Array(rows) => rows,
        Value::Object(fields) => match fields.get("data") {
            Some(Value::Array(rows)) => rows,
            _ => {
                return Err(
                    "the trade history named no list of trades, so nothing is compared".to_owned(),
                );
            }
        },
        _ => return Err("the trade history was not a list of trades".to_owned()),
    };
    Ok(rows.iter().filter_map(trade).collect())
}

pub(crate) async fn fetch_page(
    client: &Client,
    credentials: (&str, &str),
    day: &str,
    page: u32,
    pacer: &Pacer,
) -> Result<Vec<Trade>, Refusal> {
    let (client_id, access_token) = credentials;
    if !pacer.permit(Bucket::NonTrading, Priority::Background).await {
        return Err(Refusal::Failed(
            "the rate pacer is gone, so the trade history was not read".to_owned(),
        ));
    }
    let response = client
        .get(format!(
            "{API_BASE}{TRADE_HISTORY_UNVERIFIED}/{day}/{day}/{page}"
        ))
        .timeout(HTTP_TIMEOUT)
        .header("Accept", "application/json")
        .header("access-token", access_token)
        .header("client-id", client_id)
        .send()
        .await
        .map_err(|_| Refusal::Failed("the trade history read did not complete".to_owned()))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|_| Refusal::Failed("the trade history could not be received".to_owned()))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(Refusal::Failed(
            "the trade history reply was larger than expected".to_owned(),
        ));
    }
    read_trades(status.as_u16(), &String::from_utf8_lossy(&bytes))
        .map_err(|detail| Refusal::of_status(status, detail))
}

pub(crate) async fn fetch_day(
    client: &Client,
    credentials: (&str, &str),
    day: &str,
    pacer: &Pacer,
) -> Result<Vec<Trade>, Refusal> {
    let mut trades = Vec::new();
    for page in 0..MAX_PAGES {
        let found = fetch_page(client, credentials, day, page, pacer).await?;
        if found.is_empty() {
            return Ok(trades);
        }
        trades.extend(found);
    }
    Ok(trades)
}

#[cfg(test)]
#[path = "../../tests/dhan/trades.rs"]
mod tests;
