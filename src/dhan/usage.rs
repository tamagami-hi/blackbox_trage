use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use super::pacing::Bucket;
use crate::market::clock;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Count {
    second: i64,
    in_second: u64,
    day: i64,
    in_day: u64,
}

impl Count {
    pub(crate) fn note(&mut self, now_seconds: i64) {
        let day = clock::ist_day_number(now_seconds);
        if self.day != day {
            self.day = day;
            self.in_day = 0;
        }
        if self.second != now_seconds {
            self.second = now_seconds;
            self.in_second = 0;
        }
        self.in_second += 1;
        self.in_day += 1;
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
    data: Count,
    order_polls: Count,
    throttled: [Count; Bucket::ALL.len()],
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Usage {
    pub(crate) data_this_second: u64,
    pub(crate) data_today: u64,
    pub(crate) order_polls_today: u64,
    pub(crate) throttled_today: [u64; Bucket::ALL.len()],
}

static TALLY: LazyLock<Mutex<Tally>> = LazyLock::new(Mutex::default);

fn tally() -> MutexGuard<'static, Tally> {
    TALLY.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn note_grant(bucket: Bucket) {
    if bucket == Bucket::Data {
        tally().data.note(clock::now_seconds());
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
        data_this_second: tally.data.this_second(now_seconds),
        data_today: tally.data.today(now_seconds),
        order_polls_today: tally.order_polls.today(now_seconds),
        throttled_today: std::array::from_fn(|at| tally.throttled[at].today(now_seconds)),
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/usage.rs"]
mod tests;
