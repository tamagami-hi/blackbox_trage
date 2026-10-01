use std::collections::VecDeque;

use tokio::time::{Duration, Instant};

use super::pacing::{Bucket, Priority};
use crate::metrics::limits::{
    DATA_PER_DAY, DATA_PER_SECOND, NON_TRADING_PER_SECOND, ORDERS_PER_DAY, ORDERS_PER_HOUR,
    ORDERS_PER_MINUTE, ORDERS_PER_SECOND, QUOTE_GUARD_MILLIS, QUOTES_PER_SECOND,
};

pub(crate) const NON_TRADING_BACKGROUND_PER_SECOND: u64 = 8;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Window {
    per_second: u64,
    per_minute: Option<u64>,
    per_hour: Option<u64>,
    per_day: Option<u64>,
    background_per_second: u64,
    guard_millis: u64,
}

impl Window {
    pub(crate) const fn new(
        per_second: u64,
        per_minute: Option<u64>,
        per_hour: Option<u64>,
        per_day: Option<u64>,
        background_per_second: u64,
    ) -> Option<Self> {
        if per_second == 0 || background_per_second >= per_second {
            return None;
        }
        Some(Self {
            per_second,
            per_minute,
            per_hour,
            per_day,
            background_per_second,
            guard_millis: 0,
        })
    }

    pub(crate) const fn guarded(self, guard_millis: u64) -> Self {
        Self {
            guard_millis,
            ..self
        }
    }

    const fn second(&self) -> Duration {
        Duration::from_millis(1_000 + self.guard_millis)
    }

    pub(crate) fn background_spacing(&self) -> Duration {
        u32::try_from(self.background_per_second)
            .ok()
            .filter(|share| *share > 0)
            .map_or(Duration::ZERO, |share| self.second() / share)
    }

    const fn longest(&self) -> Duration {
        if self.per_day.is_some() {
            Duration::from_secs(86_400)
        } else if self.per_hour.is_some() {
            Duration::from_secs(3_600)
        } else if self.per_minute.is_some() {
            Duration::from_secs(60)
        } else {
            self.second()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ceilings {
    order: Window,
    data: Window,
    quote: Window,
    non_trading: Window,
}

impl Ceilings {
    pub(crate) fn documented() -> Option<Self> {
        Some(Self {
            order: Window::new(
                ORDERS_PER_SECOND,
                Some(ORDERS_PER_MINUTE),
                Some(ORDERS_PER_HOUR),
                Some(ORDERS_PER_DAY),
                ORDERS_PER_SECOND / 2,
            )?,
            data: Window::new(DATA_PER_SECOND, None, None, Some(DATA_PER_DAY), 2)?,
            quote: Window::new(QUOTES_PER_SECOND, None, None, None, 0)?.guarded(QUOTE_GUARD_MILLIS),
            non_trading: Window::new(
                NON_TRADING_PER_SECOND,
                None,
                None,
                None,
                NON_TRADING_BACKGROUND_PER_SECOND,
            )?,
        })
    }

    #[cfg(test)]
    pub(crate) fn with_order_window(order: Window) -> Self {
        Self {
            order,
            ..Self::documented().expect("the documented ceilings are consistent")
        }
    }

    pub(super) const fn window(&self, bucket: Bucket) -> Window {
        match bucket {
            Bucket::Order => self.order,
            Bucket::Data => self.data,
            Bucket::Quote | Bucket::HelperQuote => self.quote,
            Bucket::NonTrading | Bucket::HelperNonTrading => self.non_trading,
        }
    }

    pub(super) const fn reserves_none(&self, bucket: Bucket) -> bool {
        self.window(bucket).background_per_second == 0
    }
}

#[derive(Debug)]
pub(super) struct Meter {
    window: Window,
    grants: VecDeque<Instant>,
    background: VecDeque<Instant>,
    paused_until: Option<Instant>,
}

impl Meter {
    pub(super) fn of(window: Window) -> Self {
        Self {
            window,
            grants: VecDeque::new(),
            background: VecDeque::new(),
            paused_until: None,
        }
    }

    pub(super) fn pause_until(&mut self, at: Instant) {
        self.paused_until = Some(self.paused_until.map_or(at, |held| held.max(at)));
    }

    pub(super) fn prune(&mut self, now: Instant) {
        let horizon = self.window.longest();
        while self
            .grants
            .front()
            .is_some_and(|at| now.duration_since(*at) >= horizon)
        {
            self.grants.pop_front();
        }
        while self
            .background
            .front()
            .is_some_and(|at| now.duration_since(*at) >= self.window.second())
        {
            self.background.pop_front();
        }
    }

    pub(super) fn ready_at(&self, now: Instant, priority: Priority) -> Option<Instant> {
        let mut blocked_until: Option<Instant> = self.paused_until.filter(|until| *until > now);
        let mut consider = |span: Duration, cap: u64, log: &VecDeque<Instant>| {
            let inside: Vec<Instant> = log
                .iter()
                .copied()
                .filter(|at| now.duration_since(*at) < span)
                .collect();
            if inside.len() as u64 >= cap {
                let releases = inside
                    .len()
                    .saturating_sub(cap as usize)
                    .min(inside.len().saturating_sub(1));
                if let Some(oldest) = inside.get(releases) {
                    let at = *oldest + span;
                    blocked_until = Some(blocked_until.map_or(at, |held: Instant| held.max(at)));
                }
            }
        };

        consider(self.window.second(), self.window.per_second, &self.grants);
        if priority == Priority::Background {
            consider(
                self.window.second(),
                self.window.background_per_second,
                &self.background,
            );
        }
        if let Some(cap) = self.window.per_minute {
            consider(Duration::from_secs(60), cap, &self.grants);
        }
        if let Some(cap) = self.window.per_hour {
            consider(Duration::from_secs(3_600), cap, &self.grants);
        }
        if let Some(cap) = self.window.per_day {
            consider(Duration::from_secs(86_400), cap, &self.grants);
        }
        let spaced = self
            .background
            .back()
            .filter(|_| priority == Priority::Background)
            .map(|last| *last + self.window.background_spacing())
            .filter(|at| *at > now);
        match (blocked_until, spaced) {
            (Some(held), Some(at)) => Some(held.max(at)),
            (held, at) => held.or(at),
        }
    }

    pub(super) fn last_grant(&self) -> Option<Instant> {
        self.grants.back().copied()
    }

    pub(super) fn grant(&mut self, now: Instant, priority: Priority) {
        self.grants.push_back(now);
        if priority == Priority::Background {
            self.background.push_back(now);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/meters.rs"]
mod tests;
