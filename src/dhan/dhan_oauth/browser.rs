use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Result, bail};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::otp::{STEP_SECONDS, now_seconds, step_of};

use super::totp;
use super::types::Account;

const ENDPOINT_VARIABLE: &str = "DHAN_BROWSER_URL";
const REPLY_TIMEOUT_SECONDS: u64 = 150;
const MIN_CODE_LIFETIME_SECONDS: u64 = 25;
const MAX_REPLY_BYTES: usize = 64 * 1024;
pub(crate) const FIRST_FAILURE_GAP_SECONDS: u64 = 60;
pub(crate) const MAX_FAILURE_GAP_SECONDS: u64 = 300;
const NO_STEP: u64 = u64::MAX;

static FAILURES: AtomicU32 = AtomicU32::new(0);
static LAST_FAILURE_AT: AtomicU64 = AtomicU64::new(0);
static LAST_STEP: AtomicU64 = AtomicU64::new(NO_STEP);
static HOPELESS: AtomicBool = AtomicBool::new(false);

pub(crate) fn gap_after(failures: u32) -> u64 {
    if failures == 0 {
        return 0;
    }
    let doubled = FIRST_FAILURE_GAP_SECONDS.saturating_mul(1u64 << (failures - 1).min(16));
    doubled.min(MAX_FAILURE_GAP_SECONDS)
}

pub(crate) fn cooldown_left(failures: u32, last_failure_at: u64, now: u64) -> u64 {
    (last_failure_at + gap_after(failures)).saturating_sub(now)
}

pub(crate) fn wait_for_fresh_code(last_step: Option<u64>, now: u64) -> u64 {
    let remaining = STEP_SECONDS - (now % STEP_SECONDS);
    let reused = last_step.is_some_and(|last| step_of(now) <= last);
    if reused || remaining < MIN_CODE_LIFETIME_SECONDS {
        remaining + 1
    } else {
        0
    }
}

pub(super) fn cooldown() -> u64 {
    cooldown_left(
        FAILURES.load(Ordering::Relaxed),
        LAST_FAILURE_AT.load(Ordering::Relaxed),
        now_seconds(),
    )
}

pub(super) fn failures() -> u32 {
    FAILURES.load(Ordering::Relaxed)
}

pub(crate) fn hopeless(error: &str) -> bool {
    let lower = error.to_lowercase();
    let asked_for_sms = lower.contains("failed at otp:");
    let locked = lower.contains("-rejected:")
        && ["too many", "locked", "blocked", "try again later"]
            .iter()
            .any(|phrase| lower.contains(phrase));
    asked_for_sms || locked
}

pub(super) fn record_failure(error: &str) {
    FAILURES.fetch_add(1, Ordering::Relaxed);
    LAST_FAILURE_AT.store(now_seconds(), Ordering::Relaxed);
    HOPELESS.store(hopeless(error), Ordering::Relaxed);
}

pub(super) fn take_hopeless() -> bool {
    HOPELESS.swap(false, Ordering::Relaxed)
}

pub(super) fn record_success() {
    FAILURES.store(0, Ordering::Relaxed);
    HOPELESS.store(false, Ordering::Relaxed);
}

pub(super) fn endpoint() -> Option<String> {
    std::env::var(ENDPOINT_VARIABLE)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(crate) fn is_configured() -> bool {
    is_configured_for(Account::Trading)
}

pub(crate) fn is_configured_for(account: Account) -> bool {
    endpoint().is_some()
        && ["ACCOUNT_ID", "ACCOUNT_PIN"]
            .iter()
            .all(|name| required(&account.variable(name)).is_ok())
}

#[derive(Serialize)]
struct Request<'a> {
    #[serde(rename = "consentUrl")]
    consent_url: &'a str,
    #[serde(rename = "redirectUrl")]
    redirect_url: &'a str,
    #[serde(rename = "accountId")]
    account_id: &'a str,
    totp: &'a str,
    pin: &'a str,
}

#[derive(Deserialize)]
struct Reply {
    ok: bool,
    #[serde(rename = "tokenId")]
    token_id: Option<String>,
    stage: Option<String>,
    error: Option<String>,
}

pub(super) async fn drive(
    endpoint: &str,
    (consent_url, redirect_url): (&str, &str),
    account: Account,
) -> Result<String> {
    let account_id = required(&account.variable("ACCOUNT_ID"))?;
    let pin = required(&account.variable("ACCOUNT_PIN"))?;
    let code = fresh_code(account).await?;

    let client = Client::builder()
        .timeout(Duration::from_secs(REPLY_TIMEOUT_SECONDS))
        .build()
        .map_err(|_| anyhow::anyhow!("could not initialise the browser sidecar client"))?;

    let response = client
        .post(endpoint)
        .json(&Request {
            consent_url,
            redirect_url,
            account_id: &account_id,
            totp: &code,
            pin: &pin,
        })
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("the browser sidecar at {endpoint} did not answer"))?;

    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|_| anyhow::anyhow!("could not read the browser sidecar reply"))?;
    if body.len() > MAX_REPLY_BYTES {
        bail!("the browser sidecar reply exceeded the size limit");
    }

    let reply: Reply = serde_json::from_slice(&body).map_err(|_| {
        anyhow::anyhow!(
            "the browser sidecar answered HTTP {} with an unreadable body",
            status.as_u16()
        )
    })?;

    if !reply.ok {
        let stage = reply.stage.unwrap_or_else(|| "unknown".to_owned());
        let detail = reply
            .error
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        bail!("the browser login failed at {stage}: {detail}");
    }

    match reply.token_id {
        Some(token_id) if !token_id.trim().is_empty() => Ok(token_id),
        _ => bail!("the browser login reported success without a tokenId"),
    }
}

async fn fresh_code(account: Account) -> Result<String> {
    loop {
        let last = Some(LAST_STEP.load(Ordering::Relaxed)).filter(|step| *step != NO_STEP);
        let wait = wait_for_fresh_code(last, now_seconds());
        if wait == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
    let now = now_seconds();
    let (code, _) = totp::current_code_of(account)?;
    LAST_STEP.store(step_of(now), Ordering::Relaxed);
    Ok(code)
}

fn required(variable: &str) -> Result<String> {
    let value = std::env::var(variable)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if value.is_empty() {
        bail!("{variable} must be set for an automated browser login");
    }
    Ok(value)
}

#[cfg(test)]
#[path = "../../../tests/dhan/dhan_oauth/browser.rs"]
mod tests;
