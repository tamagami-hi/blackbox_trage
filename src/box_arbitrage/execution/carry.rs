use std::collections::BTreeSet;

use anyhow::{Context, Result, anyhow};

use super::book::Book;
use super::journal::{self, replay};
use super::records::Record;
use crate::storage::retention;

const JOURNAL_PREFIX: &str = "execution-";
const JOURNAL_SUFFIX: &str = ".jsonl";

pub(crate) fn unfinished(previous: &[Record]) -> Result<Vec<Record>> {
    let book = Book::replay(previous)
        .map_err(|refusal| anyhow!("it will not reduce: {}", refusal.describe()))?;
    let held: BTreeSet<&str> = book
        .iter()
        .filter(|record| record.state.holds_exposure())
        .map(|record| record.intent())
        .collect();
    Ok(previous
        .iter()
        .filter(|record| held.contains(record.event.intent()))
        .cloned()
        .collect())
}

pub(crate) fn missing(carried: Vec<Record>, today: &[Record]) -> Vec<Record> {
    carried
        .into_iter()
        .filter(|record| {
            !today
                .iter()
                .any(|present| present.at_ms == record.at_ms && present.event == record.event)
        })
        .collect()
}

pub(crate) fn boxes(records: &[Record], day: &str) -> usize {
    records
        .iter()
        .map(|record| record.event.intent())
        .filter(|intent| !intent.starts_with(day))
        .collect::<BTreeSet<_>>()
        .len()
}

fn previous_day(today: &str) -> Option<String> {
    let path = journal::journal_path(today);
    let directory = path.parent()?;
    retention::stamped_days(directory, JOURNAL_PREFIX, JOURNAL_SUFFIX)
        .into_iter()
        .find(|day| day.as_str() < today)
}

pub(crate) fn from_previous(today: &str) -> Result<Vec<Record>> {
    let Some(day) = previous_day(today) else {
        return Ok(Vec::new());
    };
    let path = journal::journal_path(&day);
    let bytes = std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let replayed = replay(&bytes).map_err(|damage| {
        anyhow!(
            "the journal for {day} will not replay, so its open boxes cannot be carried: {}",
            damage.describe()
        )
    })?;
    unfinished(&replayed.records)
        .with_context(|| format!("the journal for {day} cannot say which boxes are still open"))
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/carry.rs"]
mod tests;
