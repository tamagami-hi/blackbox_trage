use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use serde::{Deserialize, Serialize};

use super::clock;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Session {
    pub(crate) opens_minute: i64,
    pub(crate) closes_minute: i64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Holidays {
    days: BTreeSet<i64>,
    sessions: BTreeMap<i64, Session>,
}

impl Holidays {
    pub(crate) fn none() -> Self {
        Self::default()
    }

    pub(crate) fn from_day_numbers(days: impl IntoIterator<Item = i64>) -> Self {
        Self {
            days: days.into_iter().collect(),
            sessions: BTreeMap::new(),
        }
    }

    pub(crate) fn with_special(&self, special: &Special) -> Self {
        let parse = |day: &str| clock::day_number_of(day).ok();
        Self {
            days: self
                .days
                .iter()
                .copied()
                .chain(special.holidays.iter().filter_map(|day| parse(day)))
                .collect(),
            sessions: special
                .sessions
                .iter()
                .filter_map(|(day, session)| Some((parse(day)?, *session)))
                .collect(),
        }
    }

    pub(crate) fn contains(&self, day_number: i64) -> bool {
        self.days.contains(&day_number) && !self.sessions.contains_key(&day_number)
    }

    pub(crate) fn session_on(&self, day_number: i64) -> Option<Session> {
        self.sessions.get(&day_number).copied()
    }

    pub(crate) fn len(&self) -> usize {
        self.days.len()
    }
}

pub(crate) const EARLIEST_OPEN_MINUTE: i64 = 9 * 60;
pub(crate) const LATEST_CLOSE_MINUTE: i64 = 23 * 60 + 40;
pub(crate) const SHORTEST_SESSION_MINUTES: i64 = 15;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Special {
    #[serde(default)]
    pub(crate) holidays: BTreeSet<String>,
    #[serde(default)]
    pub(crate) sessions: BTreeMap<String, Session>,
}

impl Special {
    pub(crate) fn add_holiday(&self, day: &str) -> Result<Self, String> {
        let number = clock::day_number_of(day).map_err(|error| format!("{error:#}"))?;
        if clock::is_weekend(number) {
            return Err(format!(
                "{day} is a weekend, which is never a trading day already"
            ));
        }
        if self.sessions.contains_key(day) {
            return Err(format!("{day} is a special trading day; remove that first"));
        }
        let mut next = self.clone();
        next.holidays.insert(clock::iso_date(number));
        Ok(next)
    }

    pub(crate) fn add_session(&self, day: &str, session: Session) -> Result<Self, String> {
        let number = clock::day_number_of(day).map_err(|error| format!("{error:#}"))?;
        if session.opens_minute < EARLIEST_OPEN_MINUTE
            || session.closes_minute > LATEST_CLOSE_MINUTE
        {
            return Err(format!(
                "a special session opens at 09:00 or later and closes by {:02}:{:02}, so the \
                 morning token fetch and universe build come first and the reset falls before midnight",
                LATEST_CLOSE_MINUTE / 60,
                LATEST_CLOSE_MINUTE % 60
            ));
        }
        if session.closes_minute - session.opens_minute < SHORTEST_SESSION_MINUTES {
            return Err(format!(
                "a special session lasts at least {SHORTEST_SESSION_MINUTES} minutes"
            ));
        }
        if self.holidays.contains(day) {
            return Err(format!("{day} is a special holiday; remove that first"));
        }
        let mut next = self.clone();
        next.sessions.insert(clock::iso_date(number), session);
        Ok(next)
    }

    pub(crate) fn without(&self, day: &str) -> Self {
        let mut next = self.clone();
        next.holidays.remove(day);
        next.sessions.remove(day);
        next
    }
}

static CURRENT: RwLock<Option<Arc<Holidays>>> = RwLock::new(None);

pub(crate) fn install(calendar: Arc<Holidays>) {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Some(calendar);
}

pub(crate) fn current() -> Arc<Holidays> {
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

pub(crate) fn special_path() -> PathBuf {
    crate::config::data_path("data/market/calendar.json")
}

pub(crate) fn load_special(path: &Path) -> Special {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn save_special(path: &Path, special: &Special) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(special).map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    std::fs::rename(&temporary, path).map_err(|error| error.to_string())
}

pub(crate) fn path() -> PathBuf {
    crate::config::data_path("data/market/holidays.txt")
}

pub(crate) fn load(path: &Path) -> Holidays {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Holidays::none();
    };
    Holidays::from_day_numbers(text.lines().filter_map(parse_line))
}

fn parse_line(line: &str) -> Option<i64> {
    let trimmed = line.split('#').next().unwrap_or_default().trim();
    if trimmed.is_empty() {
        return None;
    }
    match clock::day_number_of(trimmed) {
        Ok(day) => Some(day),
        Err(error) => {
            eprintln!("ignoring holiday entry {trimmed:?}: {error:#}");
            None
        }
    }
}

pub(crate) fn is_trading_day(day_number: i64, holidays: &Holidays) -> bool {
    holidays.session_on(day_number).is_some()
        || (!clock::is_weekend(day_number) && !holidays.contains(day_number))
}

pub(crate) fn next_trading_day(day_number: i64, holidays: &Holidays) -> i64 {
    let mut candidate = day_number + 1;
    for _ in 0..30 {
        if is_trading_day(candidate, holidays) {
            return candidate;
        }
        candidate += 1;
    }
    candidate
}

#[cfg(test)]
#[path = "../../tests/market/calendar.rs"]
mod tests;
