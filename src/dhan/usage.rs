use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use super::pacing::Bucket;
use crate::market::clock;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Count {
    second: i64,
    in_second: u64,
    day: i64,
    in_day: u64,
    busiest: u64,
}

impl Count {
    pub(crate) fn note(&mut self, now_seconds: i64) {
        let day = clock::ist_day_number(now_seconds);
        if self.day != day {
            self.day = day;
            self.in_day = 0;
            self.busiest = 0;
        }
        if self.second != now_seconds {
            self.second = now_seconds;
            self.in_second = 0;
        }
        self.in_second += 1;
        self.in_day += 1;
        self.busiest = self.busiest.max(self.in_second);
    }

    pub(crate) fn busiest_today(&self, now_seconds: i64) -> u64 {
        if self.day == clock::ist_day_number(now_seconds) {
            self.busiest
        } else {
            0
        }
    }

    pub(crate) fn last_today(&self, now_seconds: i64) -> Option<i64> {
        (self.today(now_seconds) > 0).then_some(self.second)
    }

    pub(crate) fn this_second(&self, now_seconds: i64) -> u64 {
        if self.second == now_seconds {
            self.in_second
        } else {
            0
        }
    }

    pub(crate) fn today(&self, now_seconds: i64) -> u64 {
        if self.day == clock::ist_day_number(now_seconds) {
            self.in_day
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    grants: [Count; Bucket::ALL.len()],
    order_polls: Count,
    throttled: [Count; Bucket::ALL.len()],
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Category {
    pub(crate) granted_this_second: u64,
    pub(crate) granted_today: u64,
    pub(crate) busiest_second: u64,
    pub(crate) throttled_today: u64,
    pub(crate) last_throttled_s: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Usage {
    pub(crate) categories: [Category; Bucket::ALL.len()],
    pub(crate) order_polls_today: u64,
}

impl Usage {
    pub(crate) fn of(&self, bucket: Bucket) -> Category {
        Bucket::ALL
            .iter()
            .position(|held| *held == bucket)
            .map(|at| self.categories[at])
            .unwrap_or_default()
    }
}

static TALLY: LazyLock<Mutex<Tally>> = LazyLock::new(Mutex::default);

fn tally() -> MutexGuard<'static, Tally> {
    TALLY.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn note_grant(bucket: Bucket) {
    if let Some(at) = Bucket::ALL.iter().position(|held| *held == bucket) {
        tally().grants[at].note(clock::now_seconds());
    }
}

pub(crate) fn note_order_poll() {
    tally().order_polls.note(clock::now_seconds());
}

pub(crate) fn note_throttled(bucket: Bucket) {
    let at = Bucket::ALL.iter().position(|held| *held == bucket);
    if let Some(at) = at {
        tally().throttled[at].note(clock::now_seconds());
    }
}

pub(crate) fn usage(now_seconds: i64) -> Usage {
    let tally = *tally();
    Usage {
        categories: std::array::from_fn(|at| Category {
            granted_this_second: tally.grants[at].this_second(now_seconds),
            granted_today: tally.grants[at].today(now_seconds),
            busiest_second: tally.grants[at].busiest_today(now_seconds),
            throttled_today: tally.throttled[at].today(now_seconds),
            last_throttled_s: tally.throttled[at].last_today(now_seconds),
        }),
        order_polls_today: tally.order_polls.today(now_seconds),
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/usage.rs"]
mod tests;
