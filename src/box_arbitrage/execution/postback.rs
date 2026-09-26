use std::path::PathBuf;

use anyhow::{Context, Result};
use tokio::io::AsyncWriteExt;

pub(crate) const DEFAULT_POSTBACK_PATH: &str = "/dhan/order-updates";
pub(crate) const MAX_POSTBACK_BYTES: usize = 64 * 1024;

const JOURNAL_DIRECTORY: &str = "data/execution";

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Stored {
    pub(crate) day: String,
    pub(crate) bytes: usize,
}

pub(crate) fn journal_path(day: &str) -> PathBuf {
    crate::config::data_path(JOURNAL_DIRECTORY).join(format!("postbacks-{day}.jsonl"))
}

pub(crate) fn line(body: &str, source: Option<&str>, received_at_ms: i64) -> String {
    let record = serde_json::json!({
        "received_at_ms": received_at_ms,
        "source": source,
        "bytes": body.len(),
        "body": body,
    });
    format!("{record}\n")
}

pub(crate) async fn record(body: &str, source: Option<&str>) -> Result<Stored> {
    let day = crate::market::ist_today()?;
    let path = journal_path(&day);
    let directory = path.parent().context("journal path has no directory")?;

    tokio::fs::create_dir_all(directory)
        .await
        .with_context(|| format!("cannot create {}", directory.display()))?;

    let mut options = tokio::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    options.mode(0o600);

    let mut file = options
        .open(&path)
        .await
        .with_context(|| format!("cannot open {}", path.display()))?;

    let entry = line(body, source, crate::server::state::now_millis());
    file.write_all(entry.as_bytes())
        .await
        .with_context(|| format!("cannot append to {}", path.display()))?;
    file.flush().await.context("cannot flush the journal")?;
    file.sync_all()
        .await
        .context("cannot fsync the journal; the bytes are not durable yet")?;

    Ok(Stored {
        day,
        bytes: body.len(),
    })
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/postback.rs"]
mod tests;
