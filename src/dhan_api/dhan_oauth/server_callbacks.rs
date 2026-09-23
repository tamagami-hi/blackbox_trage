use super::types::is_valid_token;
use crate::dhan_api::pacing::{Bucket, Pacer, Priority};
use anyhow::{Result, bail};
use reqwest::{Client, Response, Url};
use serde::de::DeserializeOwned;
use std::time::Duration;
use time::{
    OffsetDateTime, PrimitiveDateTime, UtcOffset, format_description::well_known::Rfc3339,
    macros::format_description,
};

use super::types::{Config, ConsentResponse, DhanSession, EXPIRY_MARGIN_SECONDS, TokenResponse};

#[derive(serde::Deserialize)]
struct ApiError {
    #[serde(rename = "errorCode")]
    code: Option<String>,
    #[serde(rename = "errorType")]
    kind: Option<String>,
    #[serde(rename = "errorMessage")]
    message: Option<String>,
}

pub(super) const AUTH_BASE: &str = "https://auth.dhan.co";
const HTTP_TIMEOUT_SECONDS: u64 = 20;
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const MAX_ERROR_CHARS: usize = 120;

fn http_client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| anyhow::anyhow!("Could not initialize Dhan authentication client"))
}

async fn decode<T: DeserializeOwned>(response: Result<Response, reqwest::Error>) -> Result<T> {
    let mut response =
        response.map_err(|_| anyhow::anyhow!("Dhan authentication request failed"))?;
    let status = response.status();
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("Could not read Dhan authentication response"))?
    {
        if chunk.len() > MAX_RESPONSE_BYTES.saturating_sub(body.len()) {
            bail!("Dhan authentication response exceeded the size limit");
        }
        body.extend_from_slice(&chunk);
    }

    if !status.is_success() {
        let code = status.as_u16();
        match dhan_error(&body) {
            Some(detail) => bail!("Dhan authentication returned HTTP {code}; {detail}"),
            None => bail!("Dhan authentication returned HTTP {code}"),
        }
    }

    if let Ok(value) = serde_json::from_slice(&body) {
        return Ok(value);
    }
    match dhan_error(&body) {
        Some(detail) => bail!("Dhan rejected the request; {detail}"),
        None => bail!("Dhan authentication returned an invalid response"),
    }
}

fn dhan_error(body: &[u8]) -> Option<String> {
    let error: ApiError = serde_json::from_slice(body).ok()?;
    let code = clip(error.code.or(error.kind)?)?;
    match error.message.and_then(clip) {
        Some(message) => Some(format!("{code}: {message}")),
        None => Some(code),
    }
}

fn clip(value: String) -> Option<String> {
    let clipped: String = value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_ERROR_CHARS)
        .collect();
    (!clipped.is_empty()).then_some(clipped)
}

pub(super) async fn generate_consent(config: &Config, base: &str, pacer: &Pacer) -> Result<String> {
    if !pacer.permit(Bucket::NonTrading, Priority::Critical).await {
        anyhow::bail!("the rate pacer is gone, so no consent may be generated");
    }
    let response: ConsentResponse = decode(
        http_client()?
            .post(format!("{base}/app/generate-consent"))
            .header("app_id", &config.api_key)
            .header("app_secret", &config.api_secret)
            .query(&[("client_id", &config.client_id)])
            .send()
            .await,
    )
    .await?;
    if response.status != "success"
        || response.consent_status != "GENERATED"
        || response.consent_id.trim().is_empty()
    {
        bail!("Dhan did not generate a valid login consent");
    }
    let mut url = Url::parse(&format!("{AUTH_BASE}/login/consentApp-login"))
        .map_err(|_| anyhow::anyhow!("Invalid Dhan login endpoint"))?;
    url.query_pairs_mut()
        .append_pair("consentAppId", &response.consent_id);
    Ok(url.into())
}

pub(super) async fn exchange_token(
    config: &Config,
    token_id: &str,
    base: &str,
    pacer: &Pacer,
) -> Result<DhanSession> {
    if token_id.trim().is_empty() || token_id.len() > 4096 || token_id.chars().any(char::is_control)
    {
        bail!("Dhan callback tokenId is missing or invalid");
    }
    if !pacer.permit(Bucket::NonTrading, Priority::Critical).await {
        bail!("the rate pacer is gone, so no token may be exchanged");
    }
    let response: TokenResponse = decode(
        http_client()?
            .get(format!("{base}/app/consumeApp-consent"))
            .header("app_id", &config.api_key)
            .header("app_secret", &config.api_secret)
            .query(&[("tokenId", token_id)])
            .send()
            .await,
    )
    .await?;
    validate_session(config, response, OffsetDateTime::now_utc().unix_timestamp())
}

fn validate_session(config: &Config, response: TokenResponse, now: i64) -> Result<DhanSession> {
    if response.client_id != config.client_id {
        bail!("Dhan authenticated a different client ID");
    }
    if !is_valid_token(&response.access_token) {
        bail!("Dhan returned an invalid access token");
    }
    let expires_at = parse_expiry(&response.expiry_time)?;
    if expires_at <= now.saturating_add(EXPIRY_MARGIN_SECONDS) {
        bail!("Dhan returned an expired or nearly expired session");
    }
    Ok(DhanSession {
        client_id: response.client_id,
        api_key: config.api_key.clone(),
        access_token: response.access_token,
        expires_at,
        obtained_at: now,
    })
}

fn parse_expiry(value: &str) -> Result<i64> {
    if let Ok(timestamp) = OffsetDateTime::parse(value, &Rfc3339) {
        return Ok(timestamp.unix_timestamp());
    }
    let seconds = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
    let fractional =
        format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond]");
    let timestamp = PrimitiveDateTime::parse(value, seconds)
        .or_else(|_| PrimitiveDateTime::parse(value, fractional))
        .map_err(|_| anyhow::anyhow!("Dhan returned an invalid expiryTime"))?;
    let ist = UtcOffset::from_hms(5, 30, 0).map_err(|_| anyhow::anyhow!("Invalid IST offset"))?;
    Ok(timestamp.assume_offset(ist).unix_timestamp())
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/dhan_oauth/server_callbacks.rs"]
mod tests;
