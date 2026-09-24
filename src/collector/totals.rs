use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;

use crate::execution::book::Book;
use crate::execution::boxes::BoxState;
use crate::execution::journal;
use crate::margin::budget::Ledger;
use crate::strategy::money::{Money, format_rupees};

#[derive(Clone, Debug, Default)]
pub(crate) struct DayTotals {
    realised: Ledger,
    boxes: Vec<(String, BoxState, bool)>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct Realised {
    pub(crate) gains: String,
    pub(crate) losses: String,
    pub(crate) net: String,
}

impl Realised {
    pub(crate) fn of(ledger: Ledger) -> Self {
        Self {
            gains: format_rupees(ledger.realised_gains),
            losses: format_rupees(ledger.realised_losses),
            net: ledger
                .realised_gains
                .sub(ledger.realised_losses)
                .map_or_else(|| "does not fit".to_owned(), format_rupees),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct AllTime {
    pub(crate) days: usize,
    pub(crate) first_day: Option<String>,
    pub(crate) boxes: usize,
    pub(crate) established: usize,
    pub(crate) settled: usize,
    pub(crate) aborted: usize,
    pub(crate) unwound: usize,
    pub(crate) realised: Option<Realised>,
    pub(crate) unreadable: Vec<String>,
}

pub(crate) fn of_day(bytes: &[u8]) -> Result<DayTotals, String> {
    let replayed = journal::replay(bytes).map_err(|damage| damage.describe())?;
    let book = Book::replay(&replayed.records).map_err(|refusal| refusal.describe())?;
    Ok(DayTotals {
        realised: book.realised(),
        boxes: book
            .iter()
            .map(|held| {
                (
                    held.intent().to_owned(),
                    held.state,
                    held.position.is_some(),
                )
            })
            .collect(),
    })
}

pub(crate) fn fold<'day>(
    days: impl IntoIterator<Item = (&'day str, &'day Result<DayTotals, String>)>,
) -> AllTime {
    let mut outcome = AllTime::default();
    let mut gains = Some(Money::ZERO);
    let mut losses = Some(Money::ZERO);
    let mut latest: BTreeMap<&str, (BoxState, bool)> = BTreeMap::new();
    for (day, totals) in days {
        outcome.days += 1;
        if outcome.first_day.is_none() {
            outcome.first_day = Some(day.to_owned());
        }
        let totals = match totals {
            Ok(totals) => totals,
            Err(damage) => {
                outcome.unreadable.push(format!("{day}: {damage}"));
                continue;
            }
        };
        gains = gains.and_then(|sum| sum.add(totals.realised.realised_gains));
        losses = losses.and_then(|sum| sum.add(totals.realised.realised_losses));
        for (intent, state, established) in &totals.boxes {
            let seen = latest.entry(intent.as_str()).or_insert((*state, false));
            *seen = (*state, seen.1 || *established);
        }
    }
    outcome.boxes = latest.len();
    for (state, established) in latest.values() {
        outcome.established += usize::from(*established);
        match state {
            BoxState::Closed => outcome.settled += 1,
            BoxState::Aborted => outcome.aborted += 1,
            BoxState::Unwound => outcome.unwound += 1,
            _ => {}
        }
    }
    outcome.realised = gains.zip(losses).map(|(realised_gains, realised_losses)| {
        Realised::of(Ledger {
            realised_gains,
            realised_losses,
        })
    });
    outcome
}

type Memo = BTreeMap<PathBuf, (u64, Result<DayTotals, String>)>;

static MEMO: Mutex<Memo> = Mutex::new(BTreeMap::new());

pub(crate) fn all_time(days: &[String]) -> AllTime {
    let mut memo = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    let mut ascending: Vec<(&str, PathBuf)> = days
        .iter()
        .map(|day| (day.as_str(), journal::journal_path(day)))
        .collect();
    ascending.sort_unstable();
    for (_, path) in &ascending {
        let Ok(length) = std::fs::metadata(path).map(|found| found.len()) else {
            continue;
        };
        if memo.get(path).is_some_and(|(read, _)| *read == length) {
            continue;
        }
        let totals = std::fs::read(path)
            .map_err(|error| format!("cannot read the journal: {error}"))
            .and_then(|bytes| of_day(&bytes));
        memo.insert(path.clone(), (length, totals));
    }
    fold(
        ascending
            .iter()
            .filter_map(|(day, path)| memo.get(path).map(|(_, totals)| (*day, totals))),
    )
}

#[cfg(test)]
#[path = "../../tests/collector/totals.rs"]
mod tests;
