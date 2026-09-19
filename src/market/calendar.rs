use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::clock;

#[derive(Clone, Debug, Default)]
pub(crate) struct Holidays {
    days: BTreeSet<i64>,
}

impl Holidays {
    pub(crate) fn none() -> Self {
        Self::default()
    }

    pub(crate) fn from_day_numbers(days: impl IntoIterator<Item = i64>) -> Self {
        Self {
            days: days.into_iter().collect(),
        }
    }

    pub(crate) fn contains(&self, day_number: i64) -> bool {
        self.days.contains(&day_number)
    }

    pub(crate) fn len(&self) -> usize {
        self.days.len()
    }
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
    !clock::is_weekend(day_number) && !holidays.contains(day_number)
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
