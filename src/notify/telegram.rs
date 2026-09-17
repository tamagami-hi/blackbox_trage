use std::time::Duration;

use anyhow::{Result, bail};
use serde::Deserialize;

const TOKEN_VARIABLE: &str = "TELEGRAM_BOT_TOKEN";
const CHAT_VARIABLE: &str = "TELEGRAM_CHAT_ID";
const MAX_MESSAGE_CHARS: usize = 4096;
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_SENDS: u32 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Severity {
    Info,
    Problem,
}

impl Severity {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Info => "",
            Self::Problem => "PROBLEM ",
        }
    }
}

#[derive(Deserialize)]
struct SendError {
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

impl Channel {
    pub(crate) fn from_env() -> Option<Self> {
        let token = std::env::var(TOKEN_VARIABLE).ok()?;
        let chat_id = std::env::var(CHAT_VARIABLE).ok()?;
        (!token.trim().is_empty() && !chat_id.trim().is_empty()).then(|| Self {
            token: token.trim().to_owned(),
            chat_id: chat_id.trim().to_owned(),
        })
    }

    pub(crate) async fn send(&self, text: &str) -> Result<()> {
        let client = reqwest::Client::builder()
            .timeout(HTTP_TIMEOUT)
            .build()
            .map_err(|_| anyhow::anyhow!("cannot build the Telegram client"))?;
        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.token);

        for attempt in 1..=MAX_SENDS {
            let response = client
                .post(&url)
                .json(&serde_json::json!({
                    "chat_id": self.chat_id,
                    "text": clamp(text),
                    "disable_web_page_preview": true,
                }))
                .send()
                .await;

            let response = match response {
                Ok(response) => response,
                Err(_) if attempt < MAX_SENDS => continue,
                Err(_) => bail!("Telegram request failed"),
            };

            if response.status().is_success() {
                return Ok(());
            }
            let status = response.status();
            let wait = response
                .json::<SendError>()
                .await
                .ok()
                .and_then(|body| body.parameters)
                .and_then(|parameters| parameters.retry_after);

            match wait {
                Some(seconds) if attempt < MAX_SENDS => {
                    tokio::time::sleep(Duration::from_secs(seconds.min(60))).await;
                }
                _ => bail!("Telegram returned HTTP {}", status.as_u16()),
            }
        }
        bail!("Telegram rejected the message after {MAX_SENDS} attempts")
    }
}

pub(crate) fn clamp(text: &str) -> String {
    if text.chars().count() <= MAX_MESSAGE_CHARS {
        return text.to_owned();
    }
    let kept: String = text.chars().take(MAX_MESSAGE_CHARS - 3).collect();
    format!("{kept}...")
}

pub(crate) fn notify(severity: Severity, text: impl Into<String>) {
    let Some(channel) = Channel::from_env() else {
        return;
    };
    let body = format!("{}{}", severity.prefix(), text.into());
    tokio::spawn(async move {
        if let Err(error) = channel.send(&body).await {
            eprintln!("Telegram notification failed: {error:#}");
        }
    });
}

#[cfg(test)]
#[path = "../../tests/notify/telegram.rs"]
mod tests;
