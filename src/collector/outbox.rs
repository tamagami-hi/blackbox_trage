use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::driver::MISSED;
use crate::box_arbitrage::execution::records::{Event, Mode, Record, Unwound};
use crate::telegram::{Notice as Message, Topic, compose};

const CURSOR_DIRECTORY: &str = "data/execution";
pub(crate) const DEAD_UNWIND_ATTEMPT: u32 = 5;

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

use crate::common::money::{Money, format_inr, format_units};

fn rupees(units: i128) -> String {
    format_inr(Money::from_units(units))
}

fn strike(units: i64) -> String {
    let price = format_units(i128::from(units));
    price
        .strip_suffix(".00")
        .map_or_else(|| price.clone(), str::to_owned)
}

fn legs(units: &[u32]) -> String {
    units
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" · ")
}

fn subject(book: &Book, intent: &str) -> String {
    book.get(intent).map_or_else(
        || intent.to_owned(),
        |held| {
            let entry = &held.entry;
            format!(
                "{} box {} {}/{} {} × {}",
                match entry.mode {
                    Mode::Live => "LIVE",
                    Mode::Paper => "paper",
                },
                entry.symbol,
                strike(entry.lower_strike_units),
                strike(entry.upper_strike_units),
                entry.direction.label(),
                entry.quantity_units
            )
        },
    )
}

fn outcome(subject: &str, event: &Event) -> Option<Message> {
    let message = match event {
        Event::Established(record) => Message::info(Topic::Trade, format!("{subject} opened"))
            .fact("filled debit", rupees(record.filled_debit_units))
            .fact("entry charges", rupees(record.entry_charges_units))
            .fact("gross edge", rupees(record.gross_edge_units))
            .fact("expected net", rupees(record.expected_net_units)),
        Event::Settled(record) => Message::info(
            Topic::Trade,
            format!("{subject} closed on {}", record.reason.label()),
        )
        .fact("exit credit", rupees(record.exit_credit_units))
        .fact("charges", rupees(record.charges_incurred_units))
        .fact("realised net", rupees(record.realised_net_units)),
        Event::Aborted(record) => {
            let flat = record.residual_units.iter().all(|units| *units == 0);
            let message = if record.detail.starts_with(MISSED) {
                Message::problem(
                    Topic::Trade,
                    format!("{subject} missed after fill: its fills miss the entry gate"),
                )
                .next("every filled leg is unwound at once, at limits walked on Dhan's quote")
            } else if flat {
                Message::info(Topic::Trade, format!("{subject} aborted flat"))
            } else {
                Message::problem(
                    Topic::Trade,
                    format!("{subject} aborted holding a partial residual"),
                )
                .next("the residual is unwound, or waits for an unwind request on Trade Telemetry")
            };
            message
                .fact("residual per leg", legs(&record.residual_units))
                .fact("charges", rupees(record.charges_units))
                .error(record.detail.clone())
        }
        Event::Unwound(record) if record.attempt == DEAD_UNWIND_ATTEMPT && !flat(record) => {
            Message::problem(
                Topic::Trade,
                format!(
                    "{subject} still holds a residual after {DEAD_UNWIND_ATTEMPT} unwind attempts"
                ),
            )
            .fact("residual per leg", legs(&record.residual_units))
            .fact("charges so far", rupees(record.charges_units))
            .next(
                "the engine never stops unwinding: each attempt goes one tick deeper; check the \
                 box on Trade Telemetry and at Dhan",
            )
        }
        Event::Unwound(record) => Message::info(Topic::Trade, format!("{subject} unwound flat"))
            .fact("attempt", record.attempt)
            .fact("charges", rupees(record.charges_units))
            .fact("realised net", rupees(record.realised_net_units?)),
        Event::Intervention(record) => {
            Message::problem(Topic::Trade, format!("{subject} needs intervention"))
                .error(record.detail.clone())
                .next(
                    "nothing is inferred about this box; resolve it on Trade Telemetry once the \
                     broker's state is known",
                )
        }
        _ => return None,
    };
    Some(message)
}

fn flat(record: &Unwound) -> bool {
    record.residual_units.iter().all(|units| *units == 0)
}

pub(crate) fn batches(notices: Vec<Notice>) -> Vec<(Notice, u64)> {
    let mut batched: Vec<(Notice, u64)> = Vec::new();
    for notice in notices {
        match batched.last_mut() {
            Some((batch, count)) if compose::fits_with(&batch.text, &notice.text) => {
                compose::join(&mut batch.text, &notice.text);
                batch.seq = notice.seq;
                *count += 1;
            }
            _ => batched.push((notice, 1)),
        }
    }
    batched
}

pub(crate) fn pending(records: &[Record], book: &Book, after: u64, opened_ms: i64) -> Vec<Notice> {
    records
        .iter()
        .filter(|record| record.seq > after && record.at_ms >= opened_ms)
        .filter_map(|record| {
            outcome(&subject(book, record.event.intent()), &record.event).map(|message| Notice {
                seq: record.seq,
                text: message.html(record.at_ms.div_euclid(1_000)),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/collector/outbox.rs"]
mod tests;
