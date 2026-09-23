use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::Deserialize;

use super::instruments::master::to_price_units;
use super::instruments::subscription::Subscription;
use super::pacing::{Bucket, Pacer, Priority};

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
        if !pacer.permit(Bucket::Quote, Priority::Background).await {
            anyhow::bail!("the rate pacer is gone, so no quote call may be made");
        }
        match last_prices(client_id, access_token, instruments).await {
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

fn wire_id(instrument: &Subscription) -> Option<String> {
    instrument
        .security_id
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .map(|id| id.to_string())
}

fn body(instruments: &[Subscription]) -> BTreeMap<&'static str, Vec<i64>> {
    let mut grouped: BTreeMap<&'static str, Vec<i64>> = BTreeMap::new();
    for instrument in instruments {
        if let Some(id) = wire_id(instrument).and_then(|id| id.parse::<i64>().ok()) {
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
) -> Result<Prices> {
    if instruments.is_empty() {
        return Ok(Prices::default());
    }
    if instruments.len() > MAX_PER_REQUEST {
        bail!(
            "{} instruments exceeds the {MAX_PER_REQUEST} per market feed request",
            instruments.len()
        );
    }

    let response = Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
        .build()
        .map_err(|_| anyhow::anyhow!("could not build the market feed client"))?
        .post(format!("{API_BASE}/marketfeed/ltp"))
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("access-token", access_token)
        .header("client-id", client_id)
        .json(&body(instruments))
        .send()
        .await
        .context("the Dhan market feed request failed")?;

    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .context("could not read the Dhan market feed response")?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        bail!("the Dhan market feed response exceeded the size limit");
    }
    if !status.is_success() {
        let clipped: String = String::from_utf8_lossy(&bytes).chars().take(160).collect();
        bail!("Dhan market feed answered HTTP {status}: {clipped}");
    }

    let envelope: LtpEnvelope = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("could not decode the Dhan market feed response"))?;
    if envelope.status != "success" {
        bail!("Dhan market feed returned status {}", envelope.status);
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
                    .and_then(|segment| segment.get(&id))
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
#[path = "../../tests/dhan_api/dhan_rest_polls.rs"]
mod tests;
