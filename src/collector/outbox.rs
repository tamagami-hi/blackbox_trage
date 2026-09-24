use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::execution::book::Book;
use crate::execution::records::{Event, Record};
use crate::strategy::money::{Money, format_rupees};

const CURSOR_DIRECTORY: &str = "data/execution";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Notice {
    pub(crate) seq: u64,
    pub(crate) text: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Cursor {
    Notified,
    Projected,
}

impl Cursor {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Notified => "notified",
            Self::Projected => "projected",
        }
    }
}

pub(crate) fn cursor_path(cursor: Cursor, day: &str) -> PathBuf {
    crate::config::data_path(CURSOR_DIRECTORY).join(format!("{}-{day}.txt", cursor.prefix()))
}

pub(crate) fn read_cursor(cursor: Cursor, day: &str) -> Result<u64> {
    let path = cursor_path(cursor, day);
    match std::fs::read_to_string(&path) {
        Ok(text) => text
            .trim()
            .parse()
            .with_context(|| format!("{} does not hold a sequence", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

pub(crate) fn write_cursor(cursor: Cursor, day: &str, seq: u64) -> Result<()> {
    let path = cursor_path(cursor, day);
    let directory = path.parent().context("the cursor path has no directory")?;
    std::fs::create_dir_all(directory)
        .with_context(|| format!("cannot create {}", directory.display()))?;
    let staged = path.with_extension("tmp");
    let mut file = std::fs::File::create(&staged)
        .with_context(|| format!("cannot write {}", staged.display()))?;
    file.write_all(seq.to_string().as_bytes())
        .context("cannot write the notification cursor")?;
    file.sync_all()
        .context("cannot fsync the notification cursor")?;
    std::fs::rename(&staged, &path)
        .with_context(|| format!("cannot move the cursor into {}", path.display()))
}

fn rupees(units: i128) -> String {
    format_rupees(Money::from_units(units))
}

fn subject(book: &Book, intent: &str) -> String {
    book.get(intent).map_or_else(
        || intent.to_owned(),
        |held| {
            let entry = &held.entry;
            format!(
                "{} box {} {}/{} {} x {}",
                entry.mode.label(),
                entry.symbol,
                rupees(i128::from(entry.lower_strike_units)),
                rupees(i128::from(entry.upper_strike_units)),
                entry.direction.label(),
                entry.quantity_units
            )
        },
    )
}

fn outcome(event: &Event) -> Option<String> {
    let described = match event {
        Event::Settled(record) => format!(
            "closed on {}: realised {}, charges {}",
            record.reason.label(),
            rupees(record.realised_net_units),
            rupees(record.charges_incurred_units)
        ),
        Event::Aborted(record) => format!(
            "aborted: {}; residual {:?} per leg",
            record.detail, record.residual_units
        ),
        Event::Unwound(record) => {
            format!(
                "unwound flat: realised {}",
                rupees(record.realised_net_units?)
            )
        }
        Event::Intervention(record) => format!("needs intervention: {}", record.detail),
        _ => return None,
    };
    Some(described)
}

pub(crate) fn pending(records: &[Record], book: &Book, after: u64, opened_ms: i64) -> Vec<Notice> {
    records
        .iter()
        .filter(|record| record.seq > after && record.at_ms >= opened_ms)
        .filter_map(|record| {
            outcome(&record.event).map(|described| Notice {
                seq: record.seq,
                text: format!("{} {described}", subject(book, record.event.intent())),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/collector/outbox.rs"]
mod tests;
