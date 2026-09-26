use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

use super::history::{Cycle, cycles};
use super::postbacks::{self, Postbacks};
use super::totals::{self, AllTime, ByMode, Realised};
use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::execution::{journal, postback};
use crate::market::clock;
use crate::storage::retention;

const EXECUTION_PREFIX: &str = "execution-";
const JOURNAL_SUFFIX: &str = ".jsonl";

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct TradeDay {
    pub(crate) day: String,
    pub(crate) days: Vec<String>,
    pub(crate) journal_records: usize,
    pub(crate) torn_tail: Option<String>,
    pub(crate) damage: Option<String>,
    pub(crate) cycles: Vec<Cycle>,
    pub(crate) realised: ByMode<Realised>,
    pub(crate) all_time: AllTime,
    pub(crate) postbacks: Postbacks,
}

fn bytes_of(path: &Path) -> Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn execution(bytes: &[u8], into: &mut TradeDay) {
    let replayed = match journal::replay(bytes) {
        Ok(replayed) => replayed,
        Err(damage) => {
            into.damage = Some(format!(
                "the journal will not replay: {}",
                damage.describe()
            ));
            return;
        }
    };
    into.journal_records = replayed.records.len();
    into.torn_tail = replayed.torn_tail.as_ref().map(|damage| damage.describe());
    match Book::replay(&replayed.records) {
        Ok(book) => {
            into.cycles = cycles(&replayed.records, &book);
            into.realised = ByMode {
                paper: Realised::of_log(&book.realised_log_of(Mode::Paper)),
                live: Realised::of_log(&book.realised_log_of(Mode::Live)),
            };
        }
        Err(refusal) => {
            into.damage = Some(format!(
                "the journal does not reduce: {}",
                refusal.describe()
            ));
        }
    }
}

pub(crate) fn assemble(day: &str, journal: Option<&[u8]>, postbacks: Option<&[u8]>) -> TradeDay {
    let mut assembled = TradeDay {
        day: day.to_owned(),
        ..TradeDay::default()
    };
    if let Some(bytes) = journal {
        execution(bytes, &mut assembled);
    }
    if let Some(bytes) = postbacks {
        assembled.postbacks = postbacks::read(&String::from_utf8_lossy(bytes));
    }
    assembled
}

pub(crate) fn read(day: &str) -> Result<TradeDay> {
    clock::day_number_of(day).context("the day must be YYYY-MM-DD")?;
    let path = journal::journal_path(day);
    let root = path
        .parent()
        .map(Path::to_path_buf)
        .context("the journal path has no directory")?;
    let journal = bytes_of(&path)?;
    let postbacks = bytes_of(&postback::journal_path(day))?;
    let days = retention::stamped_days(&root, EXECUTION_PREFIX, JOURNAL_SUFFIX);
    Ok(TradeDay {
        all_time: totals::all_time(&days),
        days,
        ..assemble(day, journal.as_deref(), postbacks.as_deref())
    })
}

#[cfg(test)]
#[path = "../../tests/collector/day.rs"]
mod tests;
