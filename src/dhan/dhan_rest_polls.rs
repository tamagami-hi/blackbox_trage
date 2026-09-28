use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Result;
use reqwest::Client;
use serde::Deserialize;

use super::instruments::master::to_price_units;
use super::instruments::subscription::Subscription;
use super::pacing::{Bucket, Pacer, Priority};
use super::rate_limit::Refusal;

pub(crate) const API_BASE: &str = "https://api.dhan.co/v2";
pub(crate) const MAX_PER_REQUEST: usize = 1_000;
const HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MAX_ATTEMPTS: u32 = 4;
const RETRY_GAP: Duration = Duration::from_millis(1_200);

pub(crate) async fn last_prices_with_retry(
    client_id: &str,
    access_token: &str,
    instruments: &[Subscription],
    pacer: &Pacer,
) -> Result<Prices> {
    let mut last_error = None;
    for attempt in 1..=MAX_ATTEMPTS {
        if !pacer.permit(Bucket::Quote, Priority::Critical).await {
            anyhow::bail!("the rate pacer is gone, so no quote call may be made");
        }
        let asked = last_prices(client_id, access_token, instruments).await;
        if let Err(refusal) = &asked
            && refusal.throttled()
        {
            pacer.note_throttled(Bucket::Quote).await;
        }
        match asked.map_err(anyhow::Error::from) {
            Ok(prices) if prices.units.is_empty() && !instruments.is_empty() => {
                last_error = Some(anyhow::anyhow!(
                    "the market feed priced none of the {} instruments asked for",
                    instruments.len()
                ));
            }
            Ok(prices) => return Ok(prices),
            Err(error) => last_error = Some(error),
        }
        if attempt < MAX_ATTEMPTS {
            eprintln!(
                "spot price poll attempt {attempt} of {MAX_ATTEMPTS} failed, retrying in {}ms",
                RETRY_GAP.as_millis()
            );
            tokio::time::sleep(RETRY_GAP).await;
        }
    }
    Err(last_error
        .unwrap_or_else(|| anyhow::anyhow!("the spot price poll failed for an unknown reason")))
}

#[derive(Deserialize)]
struct LtpEnvelope {
    status: String,
    #[serde(default)]
    data: BTreeMap<String, BTreeMap<String, LtpRow>>,
}

#[derive(Deserialize)]
struct LtpRow {
    #[serde(default)]
    last_price: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Prices {
    pub(crate) units: BTreeMap<Subscription, i64>,
    pub(crate) requested: usize,
    pub(crate) missing: Vec<Subscription>,
}

fn wire_id(instrument: &Subscription) -> Option<i32> {
    crate::dhan::instruments::master::security_id_of(&instrument.security_id)
}

fn body(instruments: &[Subscription]) -> BTreeMap<&'static str, Vec<i64>> {
    let mut grouped: BTreeMap<&'static str, Vec<i64>> = BTreeMap::new();
    for instrument in instruments {
        if let Some(id) = wire_id(instrument).map(i64::from) {
            grouped
                .entry(instrument.segment.as_str())
                .or_default()
                .push(id);
        }
    }
    grouped
}

pub(crate) async fn last_prices(
    client_id: &str,
    access_token: &str,
    instruments: &[Subscription],
) -> Result<Prices, Refusal> {
    if instruments.is_empty() {
        return Ok(Prices::default());
    }
    if instruments.len() > MAX_PER_REQUEST {
        return Err(Refusal::Failed(format!(
            "{} instruments exceeds the {MAX_PER_REQUEST} per market feed request",
            instruments.len()
        )));
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
        .build()
        .map_err(|_| Refusal::Failed("could not build the market feed client".to_owned()))?;
    let response = client
        .post(format!("{API_BASE}/marketfeed/ltp"))
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("access-token", access_token)
        .header("client-id", client_id)
        .json(&body(instruments))
        .send()
        .await
        .map_err(|error| {
            Refusal::Failed(format!("the Dhan market feed request failed: {error}"))
        })?;

    let status = response.status();
    let bytes = response.bytes().await.map_err(|error| {
        Refusal::Failed(format!(
            "could not read the Dhan market feed response: {error}"
        ))
    })?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(Refusal::Failed(
            "the Dhan market feed response exceeded the size limit".to_owned(),
        ));
    }
    if !status.is_success() {
        let clipped: String = String::from_utf8_lossy(&bytes).chars().take(160).collect();
        return Err(Refusal::of_status(
            status,
            format!("Dhan market feed answered HTTP {status}: {clipped}"),
        ));
    }

    let envelope: LtpEnvelope = serde_json::from_slice(&bytes).map_err(|_| {
        Refusal::Failed("could not decode the Dhan market feed response".to_owned())
    })?;
    if envelope.status != "success" {
        return Err(Refusal::Failed(format!(
            "Dhan market feed returned status {}",
            envelope.status
        )));
    }

    Ok(collect(instruments, &envelope))
}

fn collect(instruments: &[Subscription], envelope: &LtpEnvelope) -> Prices {
    let mut prices = Prices {
        requested: instruments.len(),
        ..Prices::default()
    };
    for instrument in instruments {
        let quoted = wire_id(instrument)
            .and_then(|id| {
                envelope
                    .data
                    .get(instrument.segment.as_str())
                    .and_then(|segment| segment.get(&id.to_string()))
            })
            .map(|row| row.last_price)
            .and_then(to_price_units);
        match quoted {
            Some(units) => {
                prices.units.insert(instrument.clone(), units);
            }
            None => prices.missing.push(instrument.clone()),
        }
    }
    prices
}

#[cfg(test)]
#[path = "../../tests/dhan/dhan_rest_polls.rs"]
mod tests;
