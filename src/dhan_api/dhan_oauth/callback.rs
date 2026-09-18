use anyhow::{Context, Result, bail};
use reqwest::Url;
use std::sync::Mutex;
use tokio::sync::mpsc;

use super::types::is_valid_token;

const MAX_CALLBACK_BYTES: usize = 8192;
const MAX_ATTEMPTS: u32 = 20;
const CANDIDATE_QUEUE: usize = 8;
const REDIRECT_VARIABLE: &str = "DHAN_REDIRECT_URL";
const POSTBACK_VARIABLE: &str = "DHAN_POSTBACK_URL";

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

struct Pending {
    redirect: Url,
    sender: mpsc::Sender<String>,
    attempts: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Delivery {
    Accepted,
    NoLoginPending,
    Invalid,
    TooManyAttempts,
}

pub(crate) fn redirect_url() -> Result<Url> {
    public_url(REDIRECT_VARIABLE)
}

pub(crate) fn postback_url() -> Result<Url> {
    public_url(POSTBACK_VARIABLE)
}

fn public_url(variable: &'static str) -> Result<Url> {
    let configured =
        std::env::var(variable).with_context(|| format!("Missing {variable}"))?;
    parse_public_route(variable, &configured)
}

pub(crate) fn parse_public_route(variable: &str, value: &str) -> Result<Url> {
    let raw = value.trim();
    if raw.contains(['{', '}', '*']) {
        bail!("{variable} must not contain route metacharacters");
    }

    let url = Url::parse(raw).map_err(|_| anyhow::anyhow!("{variable} is not a URL"))?;

    if !matches!(url.scheme(), "http" | "https") {
        bail!("{variable} must be http or https");
    }
    if url.host_str().unwrap_or_default().is_empty() {
        bail!("{variable} must name a host");
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("{variable} must not carry credentials");
    }
    if url.fragment().is_some() {
        bail!("{variable} must not carry a fragment");
    }
    if url.query_pairs().any(|(key, _)| key == "tokenId") {
        bail!("{variable} must not pin tokenId");
    }

    let path = url.path();
    if path.is_empty() || path == "/" {
        bail!("{variable} needs a path, so the route is its own");
    }
    Ok(url)
}

pub(crate) fn callback_path() -> Result<String> {
    Ok(route_of(&redirect_url()?))
}

pub(crate) fn postback_path() -> Result<String> {
    Ok(route_of(&postback_url()?))
}

pub(crate) fn route_of(url: &Url) -> String {
    url.path().trim_end_matches('/').to_owned()
}

pub(super) struct Gate;

impl Drop for Gate {
    fn drop(&mut self) {
        if let Ok(mut pending) = PENDING.lock() {
            *pending = None;
        }
    }
}

pub(super) fn begin(redirect: Url) -> (Gate, mpsc::Receiver<String>) {
    let (sender, receiver) = mpsc::channel(CANDIDATE_QUEUE);
    if let Ok(mut pending) = PENDING.lock() {
        *pending = Some(Pending {
            redirect,
            sender,
            attempts: 0,
        });
    }
    (Gate, receiver)
}

pub(crate) fn deliver(query: &str) -> Delivery {
    let Ok(mut guard) = PENDING.lock() else {
        return Delivery::NoLoginPending;
    };
    let Some(pending) = guard.as_mut() else {
        return Delivery::NoLoginPending;
    };

    if pending.attempts >= MAX_ATTEMPTS {
        return Delivery::TooManyAttempts;
    }
    pending.attempts += 1;

    match callback_token(query, &pending.redirect) {
        Ok(token_id) => match pending.sender.try_send(token_id) {
            Ok(()) => Delivery::Accepted,
            Err(_) => Delivery::TooManyAttempts,
        },
        Err(_) => Delivery::Invalid,
    }
}

pub(crate) fn callback_token(query: &str, redirect: &Url) -> Result<String> {
    let prefix = redirect.as_str().split('?').next().unwrap_or_default();
    if prefix.len() + 1 + query.len() > MAX_CALLBACK_BYTES {
        bail!("Callback URL is too long");
    }
    let mut actual = redirect.clone();
    actual.set_query(Some(query));

    let tokens: Vec<_> = actual
        .query_pairs()
        .filter(|(key, _)| key == "tokenId")
        .collect();
    if tokens.len() != 1 || !is_valid_token(&tokens[0].1) {
        bail!("Callback must contain exactly one nonempty tokenId");
    }

    let supplied: Vec<_> = actual
        .query_pairs()
        .filter(|(key, _)| key != "tokenId")
        .collect();
    let configured: Vec<_> = redirect.query_pairs().collect();
    if supplied.len() != configured.len()
        || configured.iter().any(|pair| {
            supplied.iter().filter(|other| *other == pair).count()
                != configured.iter().filter(|other| *other == pair).count()
        })
    {
        bail!("Callback query does not match {REDIRECT_VARIABLE}");
    }
    Ok(tokens[0].1.to_string())
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/dhan_oauth/callback.rs"]
mod tests;
