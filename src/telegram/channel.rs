use std::time::Duration;

use anyhow::{Result, bail};
use serde::Deserialize;

use super::{compose, html, pacing};

const TOKEN_VARIABLE: &str = "TELEGRAM_BOT_TOKEN";
const CHAT_VARIABLE: &str = "TELEGRAM_CHAT_ID";
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const MAX_SENDS: u32 = 3;
pub(crate) const MAX_RETRY_AFTER_SECONDS: u64 = 60;
const UNPARSABLE: &str = "can't parse entities";

#[derive(Deserialize)]
struct SendError {
    description: Option<String>,
    parameters: Option<RetryParameters>,
}

#[derive(Deserialize)]
struct RetryParameters {
    retry_after: Option<u64>,
}

pub(crate) struct Channel {
    token: String,
    chat_id: String,
}

pub(crate) fn unparsable(detail: &str) -> bool {
    detail.contains(UNPARSABLE)
}

pub(crate) fn refusal(status: u16, description: Option<&str>) -> String {
    match description {
        Some(description) => format!("Telegram returned HTTP {status}: {description}"),
        None => format!("Telegram returned HTTP {status} with no description"),
    }
}

fn unreachable(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else {
        "failed before a reply"
    };
    format!("the Telegram request {kind}")
}

impl Channel {
    pub(crate) fn from_env() -> Option<Self> {
        let token = std::env::var(TOKEN_VARIABLE).ok()?;
        let chat_id = std::env::var(CHAT_VARIABLE).ok()?;
        (!token.trim().is_empty() && !chat_id.trim().is_empty()).then(|| Self {
            token: token.trim().to_owned(),
            chat_id: chat_id.trim().to_owned(),
        })
    }

    pub(crate) fn is_configured() -> bool {
        Self::from_env().is_some()
    }

    pub(crate) async fn send(&self, text: &str) -> Result<()> {
        let client = reqwest::Client::builder()
            .timeout(HTTP_TIMEOUT)
            .build()
            .map_err(|_| anyhow::anyhow!("cannot build the Telegram client"))?;
        let parts = compose::parts(text);
        let total = parts.len();
        for (at, part) in parts.iter().enumerate() {
            let sent = match self.send_one(&client, part, true).await {
                Err(detail) if unparsable(&detail) => {
                    eprintln!(
                        "Telegram could not read a message's markup, so it goes plain: {detail}"
                    );
                    self.send_one(&client, &html::plain(part), false).await
                }
                other => other,
            };
            if let Err(detail) = sent {
                let detail = if total > 1 {
                    format!("{detail} (part {} of {total})", at + 1)
                } else {
                    detail
                };
                pacing::failed(detail.clone());
                bail!(detail);
            }
            pacing::delivered(compose::visible(part) as u64);
        }
        Ok(())
    }

    async fn send_one(
        &self,
        client: &reqwest::Client,
        text: &str,
        marked_up: bool,
    ) -> Result<(), String> {
        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.token);
        let mut last = String::new();
        for attempt in 1..=MAX_SENDS {
            pacing::permit().await;
            let response = client
                .post(&url)
                .json(&body(&self.chat_id, text, marked_up))
                .send()
                .await;

            let response = match response {
                Ok(response) => response,
                Err(error) => {
                    last = unreachable(&error);
                    continue;
                }
            };

            if response.status().is_success() {
                return Ok(());
            }
            let status = response.status().as_u16();
            let body = response.json::<SendError>().await.ok();
            let wait = body
                .as_ref()
                .and_then(|body| body.parameters.as_ref())
                .and_then(|parameters| parameters.retry_after);
            last = refusal(
                status,
                body.as_ref().and_then(|body| body.description.as_deref()),
            );
            match wait {
                Some(seconds) if attempt < MAX_SENDS => {
                    tokio::time::sleep(Duration::from_secs(seconds.min(MAX_RETRY_AFTER_SECONDS)))
                        .await;
                }
                _ => return Err(last),
            }
        }
        Err(format!("{last}, after {MAX_SENDS} attempts"))
    }
}

pub(crate) fn body(chat_id: &str, text: &str, marked_up: bool) -> serde_json::Value {
    let mut body = serde_json::json!({
        "chat_id": chat_id,
        "text": text,
        "link_preview_options": { "is_disabled": true },
    });
    if marked_up {
        body["parse_mode"] = serde_json::Value::from("HTML");
    }
    body
}

#[cfg(test)]
#[path = "../../tests/telegram/channel.rs"]
mod tests;
