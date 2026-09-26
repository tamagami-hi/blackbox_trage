use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tokio::io::AsyncWriteExt;

use super::records::{Event, JOURNAL_VERSION, Record};

const JOURNAL_DIRECTORY: &str = "data/execution";
const CHECKSUM_CHARS: usize = 8;
const POLYNOMIAL: u32 = 0xEDB8_8320;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Damage {
    Truncated,
    Checksum { expected: u32, found: u32 },
    Malformed(String),
    UnknownVersion(u32),
    SequenceGap { expected: u64, found: u64 },
}

impl Damage {
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Truncated => "the final record was cut short".to_owned(),
            Self::Checksum { expected, found } => {
                format!("checksum {found:08x} does not match the recorded {expected:08x}")
            }
            Self::Malformed(detail) => format!("the record does not parse: {detail}"),
            Self::UnknownVersion(version) => {
                format!("record version {version} was written by a newer build")
            }
            Self::SequenceGap { expected, found } => {
                format!("sequence {found} follows {} with a gap", expected - 1)
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Replay {
    pub(crate) records: Vec<Record>,
    pub(crate) torn_tail: Option<Damage>,
    pub(crate) accepted_bytes: u64,
    pub(crate) discarded_bytes: u64,
}

impl Replay {
    pub(crate) fn next_sequence(&self) -> u64 {
        self.records.last().map_or(1, |record| record.seq + 1)
    }
}

pub(crate) fn journal_path(day: &str) -> PathBuf {
    crate::config::data_path(JOURNAL_DIRECTORY).join(format!("execution-{day}.jsonl"))
}

pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (POLYNOMIAL & mask);
        }
    }
    !crc
}

pub(crate) fn frame(record: &Record) -> Result<String> {
    let body = serde_json::to_string(record).context("cannot encode an execution record")?;
    let checksum = crc32(body.as_bytes());
    Ok(format!("{checksum:08x} {body}\n"))
}

pub(crate) fn parse(line: &str) -> Result<Record, Damage> {
    let Some((checksum, body)) = line.split_once(' ') else {
        return Err(Damage::Malformed("no checksum separator".to_owned()));
    };
    if checksum.len() != CHECKSUM_CHARS {
        return Err(Damage::Malformed(format!(
            "checksum field is {} characters",
            checksum.len()
        )));
    }
    let Ok(expected) = u32::from_str_radix(checksum, 16) else {
        return Err(Damage::Malformed("checksum is not hexadecimal".to_owned()));
    };
    let found = crc32(body.as_bytes());
    if found != expected {
        return Err(Damage::Checksum { expected, found });
    }
    let record: Record =
        serde_json::from_str(body).map_err(|error| Damage::Malformed(error.to_string()))?;
    if record.v != JOURNAL_VERSION {
        return Err(Damage::UnknownVersion(record.v));
    }
    Ok(record)
}

pub(crate) fn replay(bytes: &[u8]) -> Result<Replay, Damage> {
    let chunks: Vec<&[u8]> = bytes.split(|byte| *byte == b'\n').collect();
    let remainder = chunks.last().copied().unwrap_or_default();
    let complete = &chunks[..chunks.len().saturating_sub(1)];

    let mut outcome = Replay::default();
    let mut expected = 1_u64;
    for (at, chunk) in complete.iter().enumerate() {
        let framed = chunk.len() as u64 + 1;
        let parsed = std::str::from_utf8(chunk)
            .map_err(|error| Damage::Malformed(format!("the record is not text: {error}")))
            .and_then(parse);
        match parsed {
            Ok(record) => {
                if record.seq != expected {
                    return Err(Damage::SequenceGap {
                        expected,
                        found: record.seq,
                    });
                }
                expected = record.seq + 1;
                outcome.accepted_bytes += framed;
                outcome.records.push(record);
            }
            Err(damage) => {
                if at + 1 == complete.len() && remainder.is_empty() {
                    outcome.torn_tail = Some(damage);
                    outcome.discarded_bytes = framed;
                    return Ok(outcome);
                }
                return Err(damage);
            }
        }
    }

    if !remainder.is_empty() {
        outcome.torn_tail = Some(Damage::Truncated);
        outcome.discarded_bytes = remainder.len() as u64;
    }
    Ok(outcome)
}

#[derive(Debug)]
pub(crate) struct Journal {
    path: PathBuf,
    file: tokio::fs::File,
    next: u64,
    length: u64,
    poisoned: bool,
}

impl Journal {
    pub(crate) async fn open(path: PathBuf) -> Result<(Self, Replay)> {
        let directory = path.parent().context("journal path has no directory")?;
        tokio::fs::create_dir_all(directory)
            .await
            .with_context(|| format!("cannot create {}", directory.display()))?;

        let existing = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        let outcome = replay(&existing).map_err(|damage| {
            anyhow::anyhow!(
                "{} is corrupt and was not truncated: {}",
                path.display(),
                damage.describe()
            )
        })?;

        let mut options = tokio::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        options.mode(0o600);
        let file = options
            .open(&path)
            .await
            .with_context(|| format!("cannot open {}", path.display()))?;

        if outcome.torn_tail.is_some() {
            file.set_len(outcome.accepted_bytes)
                .await
                .with_context(|| format!("cannot truncate {}", path.display()))?;
            file.sync_all()
                .await
                .context("cannot fsync the truncated journal")?;
        }

        let next = outcome.next_sequence();
        let length = outcome.accepted_bytes;
        Ok((
            Self {
                path,
                file,
                next,
                length,
                poisoned: false,
            },
            outcome,
        ))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) const fn written(&self) -> u64 {
        self.next.saturating_sub(1)
    }

    pub(crate) async fn append(&mut self, at_ms: i64, event: Event) -> Result<Record> {
        if self.poisoned {
            anyhow::bail!(
                "{} refuses further records: an earlier append failed and could not be \
                 undone, so the file ends in a partial record that only a restart's replay \
                 may discard",
                self.path.display()
            );
        }
        let record = self.preview(at_ms, event);
        let line = frame(&record)?;
        if let Err(error) = self.write(line.as_bytes()).await {
            self.restore().await;
            return Err(error);
        }
        self.next += 1;
        self.length += line.len() as u64;
        Ok(record)
    }

    pub(crate) const fn preview(&self, at_ms: i64, event: Event) -> Record {
        Record {
            v: JOURNAL_VERSION,
            seq: self.next,
            at_ms,
            event,
        }
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.file
            .write_all(bytes)
            .await
            .with_context(|| format!("cannot append to {}", self.path.display()))?;
        self.file
            .flush()
            .await
            .context("cannot flush the journal")?;
        self.file
            .sync_all()
            .await
            .context("cannot fsync the journal; the intent is not durable yet")
    }

    async fn restore(&mut self) {
        let restored = match self.file.set_len(self.length).await {
            Ok(()) => self.file.sync_all().await,
            Err(error) => Err(error),
        };
        if restored.is_err() {
            self.poisoned = true;
        }
    }

    #[cfg(test)]
    pub(crate) async fn fail_writes(&mut self) {
        self.file = tokio::fs::File::open(&self.path)
            .await
            .expect("the journal reopens read-only");
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/journal.rs"]
mod tests;
