use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use super::dhan_rest_polls::API_BASE;
use super::orders::updates::{present, price_units};
use super::pacing::{Bucket, Pacer, Priority};
use super::rate_limit::Refusal;
use crate::common::money::Money;

const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const AVAILABLE_KEYS: [&str; 2] = ["availabelBalance", "availableBalance"];
const UTILISED_KEYS: [&str; 1] = ["utilizedAmount"];
const SOD_LIMIT_KEYS: [&str; 1] = ["sodLimit"];
const COLLATERAL_KEYS: [&str; 1] = ["collateralAmount"];
const RECEIVABLE_KEYS: [&str; 1] = ["receiveableAmount"];
const BLOCKED_PAYOUT_KEYS: [&str; 1] = ["blockedPayoutAmount"];
const WITHDRAWABLE_KEYS: [&str; 1] = ["withdrawableBalance"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Funds {
    pub(crate) available: Money,
    pub(crate) utilised: Option<Money>,
    pub(crate) sod_limit: Option<Money>,
    pub(crate) collateral: Option<Money>,
    pub(crate) receivable: Option<Money>,
    pub(crate) blocked_payout: Option<Money>,
    pub(crate) withdrawable: Option<Money>,
}

pub(crate) fn money_of(text: &str) -> Option<Money> {
    let text = text.trim();
    let (negative, digits) = text
        .strip_prefix('-')
        .map_or((false, text), |rest| (true, rest));
    let units = i128::from(price_units(digits)?);
    Some(Money::from_units(if negative { -units } else { units }))
}

pub(crate) fn read_funds(http_status: u16, body: &str) -> Result<Funds, String> {
    let parsed = serde_json::from_str::<Value>(body)
        .map_err(|_| format!("HTTP {http_status} answered with no readable fund limits"))?;
    if !(200..300).contains(&http_status) {
        return Err(format!("HTTP {http_status} refused the fund limit read"));
    }
    let field = |keys: &[&str]| present(&parsed, keys).and_then(|text| money_of(&text));
    let available = field(&AVAILABLE_KEYS).ok_or_else(|| {
        "the fund limits named no available balance, so nothing may be rebased on them".to_owned()
    })?;
    Ok(Funds {
        available,
        utilised: field(&UTILISED_KEYS),
        sod_limit: field(&SOD_LIMIT_KEYS),
        collateral: field(&COLLATERAL_KEYS),
        receivable: field(&RECEIVABLE_KEYS),
        blocked_payout: field(&BLOCKED_PAYOUT_KEYS),
        withdrawable: field(&WITHDRAWABLE_KEYS),
    })
}

pub(crate) async fn fetch(
    client: &Client,
    client_id: &str,
    access_token: &str,
    pacer: &Pacer,
) -> Result<Funds, Refusal> {
    if !pacer.permit(Bucket::NonTrading, Priority::Background).await {
        return Err(Refusal::Failed(
            "the rate pacer is gone, so the fund limits were not read".to_owned(),
        ));
    }
    let response = client
        .get(format!("{API_BASE}/fundlimit"))
        .timeout(HTTP_TIMEOUT)
        .header("Accept", "application/json")
        .header("access-token", access_token)
        .header("client-id", client_id)
        .send()
        .await
        .map_err(|error| {
            Refusal::Failed(format!("the fund limit read did not complete: {error}"))
        })?;
    let status = response.status();
    let bytes = response.bytes().await.map_err(|error| {
        Refusal::Failed(format!("the fund limits could not be received: {error}"))
    })?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(Refusal::Failed(
            "the fund limit reply was larger than expected".to_owned(),
        ));
    }
    read_funds(status.as_u16(), &String::from_utf8_lossy(&bytes))
        .map_err(|detail| Refusal::of_status(status, detail))
}

#[cfg(test)]
#[path = "../../tests/dhan/funds.rs"]
mod tests;
