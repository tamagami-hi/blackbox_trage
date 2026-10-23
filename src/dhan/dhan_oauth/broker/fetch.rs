use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::Client;
use reqwest::header::{LOCATION, RETRY_AFTER, SERVER};
use reqwest::redirect::Policy;

use super::config::{Seeded, Service};
use super::reply::{Answer, Reply, classify};

pub(crate) const TOKEN_PATH: &str = "/api/v1/token";
const USER_AGENT: &str = concat!("blackbox-trage/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REPLY_BYTES: usize = 64 * 1024;

pub(crate) fn client(https_only: bool) -> Result<Client> {
    Client::builder()
        .redirect(Policy::none())
        .timeout(TIMEOUT)
        .user_agent(USER_AGENT)
        .https_only(https_only)
        .build()
        .context("cannot build the broker login client")
}

async fn body_of(mut response: reqwest::Response) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("the broker login reply broke off: {}", error.without_url()))?
    {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_REPLY_BYTES {
            return Err("the broker login reply is larger than 64 KiB".to_owned());
        }
    }
    Ok(body)
}

pub(crate) async fn fetch_once(
    client: &Client,
    service: &Service,
    account: &Seeded,
    unix_seconds: i64,
) -> Reply {
    let code = crate::otp::code_at(
        &account.seed,
        u64::try_from(unix_seconds).unwrap_or_default(),
    );
    let sent = client
        .post(format!("{}{TOKEN_PATH}", service.url))
        .header("CF-Access-Client-Id", &service.cf_client_id)
        .header("CF-Access-Client-Secret", &service.cf_client_secret)
        .json(&serde_json::json!({ "client_id": account.client_id, "totp": code }))
        .send()
        .await;
    let response = match sent {
        Ok(response) => response,
        Err(error) => {
            return Reply::Unavailable(format!(
                "the broker login service could not be reached: {}",
                error.without_url()
            ));
        }
    };
    let status = response.status().as_u16();
    let header = |name| {
        response
            .headers()
            .get(name)
            .and_then(|value: &reqwest::header::HeaderValue| value.to_str().ok())
            .map(str::to_owned)
    };
    let (server, location, retry_after) = (header(SERVER), header(LOCATION), header(RETRY_AFTER));
    let body = match body_of(response).await {
        Ok(body) => body,
        Err(detail) => return Reply::Unavailable(detail),
    };
    classify(
        &Answer {
            status,
            server: server.as_deref(),
            location: location.as_deref(),
            retry_after: retry_after.as_deref(),
            body: &body,
        },
        &account.client_id,
        crate::market::clock::now_seconds(),
    )
}
