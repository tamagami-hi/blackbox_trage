use std::time::Duration;

use serde::Deserialize;

use super::super::types::is_valid_token;

const CODE_USED_WAIT: (u64, u64, u64) = (1, 31, 30);
const NO_TOKEN_WAIT: (u64, u64, u64) = (30, 300, 60);
const LOCKED_WAIT: (u64, u64, u64) = (1, 600, 600);
const RATE_LIMITED_WAIT: (u64, u64, u64) = (1, 120, 60);
const UNAVAILABLE_WAIT: u64 = 60;

pub(crate) struct Fetched {
    pub(crate) client_id: String,
    pub(crate) access_token: String,
    pub(crate) obtained_at: i64,
    pub(crate) expires_at: i64,
}

pub(crate) enum Reply {
    Token(Fetched),
    CodeUsed(Duration),
    NoTokenYet(Duration),
    Throttled(Duration, &'static str),
    Stop(String),
    Unavailable(String),
}

pub(crate) struct Answer<'held> {
    pub(crate) status: u16,
    pub(crate) server: Option<&'held str>,
    pub(crate) location: Option<&'held str>,
    pub(crate) retry_after: Option<&'held str>,
    pub(crate) body: &'held [u8],
}

#[derive(Deserialize)]
struct Granted {
    client_id: String,
    access_token: String,
    #[serde(default)]
    obtained_at: Option<String>,
    expires_in: i64,
}

#[derive(Deserialize)]
struct Refused {
    error: String,
}

fn wait_of(retry_after: Option<&str>, (low, high, otherwise): (u64, u64, u64)) -> Duration {
    let seconds = retry_after
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .unwrap_or(otherwise);
    Duration::from_secs(seconds.clamp(low, high))
}

fn unix_of(rfc3339: &str) -> Option<i64> {
    time::OffsetDateTime::parse(rfc3339, &time::format_description::well_known::Rfc3339)
        .ok()
        .map(time::OffsetDateTime::unix_timestamp)
}

fn host_of(location: &str) -> &str {
    let rest = location
        .split_once("://")
        .map_or(location, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

fn granted(body: &[u8], asked: &str, now: i64) -> Reply {
    let Ok(granted) = serde_json::from_slice::<Granted>(body) else {
        return Reply::Stop("the broker login service answered 200 without a token".to_owned());
    };
    if granted.client_id != asked {
        return Reply::Stop(format!(
            "the broker login service answered for client {} when {asked} was asked for",
            granted.client_id
        ));
    }
    if !is_valid_token(&granted.access_token) || granted.expires_in <= 0 {
        return Reply::Stop(
            "the broker login service answered 200 with an unusable or expired token".to_owned(),
        );
    }
    Reply::Token(Fetched {
        client_id: granted.client_id,
        access_token: granted.access_token,
        obtained_at: granted
            .obtained_at
            .as_deref()
            .and_then(unix_of)
            .unwrap_or(now),
        expires_at: now.saturating_add(granted.expires_in),
    })
}

fn from_cloudflare(answer: &Answer<'_>) -> bool {
    answer
        .server
        .is_some_and(|server| server.eq_ignore_ascii_case("cloudflare"))
        && serde_json::from_slice::<Refused>(answer.body).is_err()
}

pub(crate) fn classify(answer: &Answer<'_>, asked: &str, now: i64) -> Reply {
    if (300..400).contains(&answer.status) {
        return Reply::Stop(format!(
            "the broker login service redirected to {} instead of answering: Cloudflare Access \
             did not accept the service token; check BROKER_LOGIN_CF_CLIENT_ID and its secret",
            answer.location.map_or("an unnamed place", host_of)
        ));
    }
    if answer.status == 403 && from_cloudflare(answer) {
        let banned = String::from_utf8_lossy(answer.body).contains("1010");
        return Reply::Stop(if banned {
            "Cloudflare refused the request's user-agent (error 1010) before the broker login \
             service saw it"
                .to_owned()
        } else {
            "Cloudflare refused the request before the broker login service saw it: the service \
             token is missing, wrong or revoked"
                .to_owned()
        });
    }
    if answer.status == 200 {
        return granted(answer.body, asked, now);
    }
    let error = serde_json::from_slice::<Refused>(answer.body)
        .map(|refused| refused.error)
        .unwrap_or_default();
    match (answer.status, error.as_str()) {
        (409, "code_already_used") => Reply::CodeUsed(wait_of(answer.retry_after, CODE_USED_WAIT)),
        (503, "no_token_yet") => Reply::NoTokenYet(wait_of(answer.retry_after, NO_TOKEN_WAIT)),
        (503, "not_configured") => Reply::Stop(
            "the broker login service is up but not configured; it needs the operator".to_owned(),
        ),
        (401, _) => Reply::Stop(
            "the broker login service refused the request: a wrong code, an unknown client ID, \
             or the Access token did not verify; check the token API seed, the client ID and \
             the clock"
                .to_owned(),
        ),
        (429, "locked") => Reply::Throttled(
            wait_of(answer.retry_after, LOCKED_WAIT),
            "locked out after wrong codes; the operator is alerted by the service",
        ),
        (429, _) => Reply::Throttled(
            wait_of(answer.retry_after, RATE_LIMITED_WAIT),
            "rate limited",
        ),
        (400, _) => Reply::Stop("the broker login service called the request malformed".to_owned()),
        (status, _) => Reply::Unavailable(format!(
            "the broker login service answered {status}; tried again in {UNAVAILABLE_WAIT} s at \
             the earliest"
        )),
    }
}

#[cfg(test)]
#[path = "../../../../tests/dhan/dhan_oauth/broker/reply.rs"]
mod tests;
