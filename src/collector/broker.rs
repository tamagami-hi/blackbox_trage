use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};

use anyhow::{Context, Result};

use crate::box_arbitrage::execution::postback;
use crate::market::clock;

pub(crate) const ORDER_STREAM: &str = "order_stream";
const PREFIX: &str = "order-updates-";
const SUFFIX: &str = ".jsonl";

static RECORDER: OnceLock<Sender<(String, i64)>> = OnceLock::new();

pub(crate) fn root() -> PathBuf {
    crate::config::data_path("data/execution")
}

pub(crate) fn file_of(root: &Path, day: &str) -> PathBuf {
    root.join(format!("{PREFIX}{day}{SUFFIX}"))
}

pub(crate) fn append(root: &Path, raw: &str, received_at_ms: i64) -> Result<()> {
    fs::create_dir_all(root).context("cannot create the execution directory")?;
    let day = clock::iso_date(clock::ist_day_number(received_at_ms / 1_000));
    let path = file_of(root, &day);
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(&path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    let line = postback::line(raw, Some(ORDER_STREAM), received_at_ms);
    file.write_all(line.as_bytes())
        .with_context(|| format!("cannot append to {}", path.display()))?;
    file.sync_all()
        .with_context(|| format!("cannot fsync {}", path.display()))
}

pub(crate) fn attach(root: PathBuf) {
    let (sender, receiver) = mpsc::channel::<(String, i64)>();
    if RECORDER.set(sender).is_err() {
        return;
    }
    let started = std::thread::Builder::new()
        .name("broker-messages".to_owned())
        .spawn(move || {
            while let Ok((raw, received_at_ms)) = receiver.recv() {
                if let Err(error) = append(&root, &raw, received_at_ms) {
                    eprintln!("could not keep an order stream message: {error:#}");
                }
            }
        });
    if let Err(error) = started {
        eprintln!("could not start the broker message recorder: {error}");
    }
}

pub(crate) fn keep(raw: &str) {
    if let Some(sender) = RECORDER.get() {
        drop(sender.send((raw.to_owned(), crate::server::state::now_millis())));
    }
}

#[cfg(test)]
#[path = "../../tests/collector/broker.rs"]
mod tests;
