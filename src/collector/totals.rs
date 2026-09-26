use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;

use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::journal;
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::margin::budget::{Ledger, Ledgers};
use crate::common::money::{Money, format_rupees};

#[derive(Clone, Debug, Default)]
pub(crate) struct DayTotals {
    paper_log: Vec<(i64, Money)>,
    live_log: Vec<(i64, Money)>,
    boxes: Vec<(String, BoxState, bool, Mode)>,
}

impl DayTotals {
    fn log_of(&self, mode: Mode) -> &[(i64, Money)] {
        match mode {
            Mode::Paper => &self.paper_log,
            Mode::Live => &self.live_log,
        }
    }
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
                .map_or_else(|| UNFIT.to_owned(), format_rupees),
        }
    }

    pub(crate) fn of_log(log: &[(i64, Money)]) -> Self {
        Ledger::of_since(log, i64::MIN).map_or_else(Self::unfit, Self::of)
    }

    fn unfit() -> Self {
        Self {
            gains: UNFIT.to_owned(),
            losses: UNFIT.to_owned(),
            net: UNFIT.to_owned(),
        }
    }
}

const UNFIT: &str = "does not fit";

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct ByMode<T> {
    pub(crate) paper: T,
    pub(crate) live: T,
}

impl<T> ByMode<T> {
    fn of(mut make: impl FnMut(Mode) -> T) -> Self {
        Self {
            paper: make(Mode::Paper),
            live: make(Mode::Live),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct ModeDay {
    pub(crate) settled: usize,
    pub(crate) aborted: usize,
    pub(crate) unwound: usize,
    pub(crate) realised: Realised,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct DayLedger {
    pub(crate) day: String,
    pub(crate) paper: ModeDay,
    pub(crate) live: ModeDay,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct ModeTotals {
    pub(crate) boxes: usize,
    pub(crate) established: usize,
    pub(crate) settled: usize,
    pub(crate) aborted: usize,
    pub(crate) unwound: usize,
    pub(crate) realised: Option<Realised>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct AllTime {
    pub(crate) days: usize,
    pub(crate) first_day: Option<String>,
    pub(crate) paper: ModeTotals,
    pub(crate) live: ModeTotals,
    pub(crate) by_day: Vec<DayLedger>,
    pub(crate) unreadable: Vec<String>,
}

pub(crate) fn of_day(bytes: &[u8]) -> Result<DayTotals, String> {
    let replayed = journal::replay(bytes).map_err(|damage| damage.describe())?;
    let book = Book::replay(&replayed.records).map_err(|refusal| refusal.describe())?;
    Ok(DayTotals {
        paper_log: book.realised_log_of(Mode::Paper),
        live_log: book.realised_log_of(Mode::Live),
        boxes: book
            .iter()
            .map(|held| {
                (
                    held.intent().to_owned(),
                    held.state,
                    held.position.is_some(),
                    held.entry.mode,
                )
            })
            .collect(),
    })
}

fn mode_day(totals: &DayTotals, mode: Mode) -> ModeDay {
    let ended = |wanted: BoxState| {
        totals
            .boxes
            .iter()
            .filter(|(_, state, _, held)| *state == wanted && *held == mode)
            .count()
    };
    ModeDay {
        settled: ended(BoxState::Closed),
        aborted: ended(BoxState::Aborted),
        unwound: ended(BoxState::Unwound),
        realised: Realised::of_log(totals.log_of(mode)),
    }
}

fn mode_totals(
    latest: &BTreeMap<&str, (BoxState, bool, Mode)>,
    mode: Mode,
    ledger: Option<Ledger>,
) -> ModeTotals {
    let mut totals = ModeTotals {
        realised: ledger.map(Realised::of),
        ..ModeTotals::default()
    };
    for (state, established, _) in latest.values().filter(|(_, _, held)| *held == mode) {
        totals.boxes += 1;
        totals.established += usize::from(*established);
        match state {
            BoxState::Closed => totals.settled += 1,
            BoxState::Aborted => totals.aborted += 1,
            BoxState::Unwound => totals.unwound += 1,
            _ => {}
        }
    }
    totals
}

pub(crate) fn fold<'day>(
    days: impl IntoIterator<Item = (&'day str, &'day Result<DayTotals, String>)>,
) -> AllTime {
    let mut outcome = AllTime::default();
    let mut ledgers = ByMode {
        paper: Some(Ledger::default()),
        live: Some(Ledger::default()),
    };
    let mut latest: BTreeMap<&str, (BoxState, bool, Mode)> = BTreeMap::new();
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
        let day_ledger = ByMode::of(|mode| mode_day(totals, mode));
        outcome.by_day.push(DayLedger {
            day: day.to_owned(),
            paper: day_ledger.paper,
            live: day_ledger.live,
        });
        let add = |sum: Option<Ledger>, mode: Mode| {
            sum.zip(Ledger::of_since(totals.log_of(mode), i64::MIN))
                .and_then(|(sum, today)| sum.plus(today))
        };
        ledgers = ByMode {
            paper: add(ledgers.paper, Mode::Paper),
            live: add(ledgers.live, Mode::Live),
        };
        for (intent, state, established, mode) in &totals.boxes {
            let seen = latest
                .entry(intent.as_str())
                .or_insert((*state, false, *mode));
            *seen = (*state, seen.1 || *established, *mode);
        }
    }
    outcome.by_day.reverse();
    outcome.paper = mode_totals(&latest, Mode::Paper, ledgers.paper);
    outcome.live = mode_totals(&latest, Mode::Live, ledgers.live);
    outcome
}

type Memo = BTreeMap<PathBuf, (u64, Result<DayTotals, String>)>;

static MEMO: Mutex<Memo> = Mutex::new(BTreeMap::new());

fn refreshed<'days>(memo: &mut Memo, days: &'days [String]) -> Vec<(&'days str, PathBuf)> {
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
    ascending
}

pub(crate) fn all_time(days: &[String]) -> AllTime {
    let mut memo = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    let ascending = refreshed(&mut memo, days);
    fold(
        ascending
            .iter()
            .filter_map(|(day, path)| memo.get(path).map(|(_, totals)| (*day, totals))),
    )
}

pub(crate) fn realised_since<'day>(
    days: impl IntoIterator<Item = &'day Result<DayTotals, String>>,
    since_ms: i64,
) -> Result<Ledgers, String> {
    days.into_iter()
        .try_fold(Ledgers::default(), |ledgers, totals| {
            let totals = totals.as_ref().map_err(Clone::clone)?;
            let paper = Ledger::of_since(&totals.paper_log, since_ms)
                .and_then(|day| ledgers.paper.plus(day));
            let live =
                Ledger::of_since(&totals.live_log, since_ms).and_then(|day| ledgers.live.plus(day));
            paper
                .zip(live)
                .map(|(paper, live)| Ledgers { paper, live })
                .ok_or_else(|| "the realised ledger overflowed".to_owned())
        })
}

pub(crate) fn realised_before_today(today: &str, since_ms: i64) -> Result<Ledgers, String> {
    let path = journal::journal_path(today);
    let root = path
        .parent()
        .ok_or_else(|| "the journal path has no directory".to_owned())?;
    let days = crate::storage::retention::stamped_days(root, "execution-", ".jsonl");
    realised_before(&days, today, since_ms)
}

pub(crate) fn realised_before(
    days: &[String],
    today: &str,
    since_ms: i64,
) -> Result<Ledgers, String> {
    let earlier: Vec<String> = days
        .iter()
        .filter(|day| day.as_str() < today)
        .cloned()
        .collect();
    let mut memo = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    let ascending = refreshed(&mut memo, &earlier);
    realised_since(
        ascending
            .iter()
            .filter_map(|(_, path)| memo.get(path).map(|(_, totals)| totals)),
        since_ms,
    )
}

#[cfg(test)]
#[path = "../../tests/collector/totals.rs"]
mod tests;
