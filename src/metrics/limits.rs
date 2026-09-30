use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use serde::Serialize;

use super::Metric;
use crate::dhan::pacing::Bucket;
use crate::dhan::usage::Usage as ApiUsage;
use crate::market::clock;
use crate::telegram::compose::MAX_MESSAGE_CHARS;
use crate::telegram::pacing::{MESSAGES_PER_MINUTE, Usage};

pub(crate) const CONSENTS_PER_DAY: u64 = 25;
pub(crate) const ORDERS_PER_SECOND: u64 = 10;
pub(crate) const ORDERS_PER_MINUTE: u64 = 250;
pub(crate) const ORDERS_PER_HOUR: u64 = 1_000;
pub(crate) const ORDERS_PER_DAY: u64 = 7_000;
pub(crate) const DATA_PER_SECOND: u64 = 5;
pub(crate) const DATA_PER_DAY: u64 = 100_000;
pub(crate) const QUOTES_PER_SECOND: u64 = 1;
pub(crate) const QUOTE_GUARD_MILLIS: u64 = 200;
pub(crate) const THROTTLE_PAUSE_SECONDS: u64 = 5;
pub(crate) const THROTTLE_PAUSE_EVIDENCE: &str = "dhan-429-cooldown-undocumented-unverified";
pub(crate) const QUOTES_WINDOW: &str = "per 1.2 s";
pub(crate) const NON_TRADING_PER_SECOND: u64 = 20;
pub(crate) const INSTRUMENTS_PER_CONNECTION: u64 = 5_000;
pub(crate) const INSTRUMENTS_PER_MESSAGE: u64 = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    Documented,
    Observed,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LimitRow {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) used: Metric<u64>,
    pub(crate) cap: u64,
    pub(crate) window: &'static str,
    pub(crate) source: Source,
    pub(crate) depletes: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ThrottleRow {
    pub(crate) category: &'static str,
    pub(crate) today: u64,
    pub(crate) pauses: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LimitsView {
    pub(crate) trading_day: String,
    pub(crate) rows: Vec<LimitRow>,
    pub(crate) order_polls: Metric<u64>,
    pub(crate) total_polls: Metric<u64>,
    pub(crate) orders_busiest_second: u64,
    pub(crate) throttled: Vec<ThrottleRow>,
    pub(crate) throttle_pause: String,
    pub(crate) telegram_failure: Option<String>,
}

impl LimitsView {
    pub(crate) fn with_orders(mut self, today: u64, busiest_second: u64, this_second: u64) -> Self {
        for row in &mut self.rows {
            match row.key {
                "orders_per_day" => row.used = Metric::measured(today),
                "orders_per_second" => row.used = Metric::measured(this_second),
                _ => {}
            }
        }
        self.orders_busiest_second = busiest_second;
        self
    }

    pub(crate) fn with_telegram(mut self, usage: Usage) -> Self {
        self.rows.push(LimitRow {
            key: "telegram_per_minute",
            label: "Telegram messages to the group",
            used: Metric::measured(usage.in_last_minute),
            cap: MESSAGES_PER_MINUTE,
            window: "per minute",
            source: Source::Documented,
            depletes: true,
        });
        self.rows.push(LimitRow {
            key: "telegram_message_chars",
            label: "longest Telegram message",
            used: Metric::from_option(usage.longest_message),
            cap: MAX_MESSAGE_CHARS as u64,
            window: "per message",
            source: Source::Documented,
            depletes: false,
        });
        self.telegram_failure = usage.failure;
        self
    }

    pub(crate) fn with_api(mut self, usage: ApiUsage) -> Self {
        for row in &mut self.rows {
            match row.key {
                "data_per_second" => row.used = Metric::measured(usage.data_this_second),
                "data_per_day" => row.used = Metric::measured(usage.data_today),
                _ => {}
            }
        }
        self.order_polls = Metric::measured(usage.order_polls_today);
        self.throttled = Bucket::ALL
            .iter()
            .enumerate()
            .map(|(at, bucket)| ThrottleRow {
                category: bucket.label(),
                today: usage.throttled_today[at],
                pauses: bucket.pauses_on_throttle(),
            })
            .collect();
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Limits {
    day: i64,
    consents: u64,
    rest_calls: u64,
    quotes_this_second: PerSecond,
    rest_this_second: PerSecond,
    subscribed: Option<u64>,
    largest_message: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default)]
struct PerSecond {
    second: i64,
    count: u64,
}

impl PerSecond {
    const fn note(&mut self, second: i64) {
        if self.second != second {
            self.second = second;
            self.count = 0;
        }
        self.count += 1;
    }

    const fn at(&self, second: i64) -> u64 {
        if self.second == second { self.count } else { 0 }
    }
}

impl Limits {
    fn roll(&mut self, now_seconds: i64) {
        let today = clock::ist_day_number(now_seconds);
        if self.day != today {
            self.day = today;
            self.consents = 0;
            self.rest_calls = 0;
        }
    }

    pub(crate) fn record_quote_call(&mut self, now_seconds: i64) {
        self.roll(now_seconds);
        self.quotes_this_second.note(now_seconds);
    }

    pub(crate) fn record_consent(&mut self, now_seconds: i64) {
        self.roll(now_seconds);
        self.consents += 1;
        self.rest_calls += 1;
        self.rest_this_second.note(now_seconds);
    }

    pub(crate) fn record_rest_call(&mut self, now_seconds: i64) {
        self.roll(now_seconds);
        self.rest_calls += 1;
        self.rest_this_second.note(now_seconds);
    }

    pub(crate) fn set_universe(&mut self, instruments: u64, largest_message: u64) {
        self.subscribed = Some(instruments);
        self.largest_message = Some(largest_message);
    }

    pub(crate) fn clear_universe(&mut self) {
        self.subscribed = None;
        self.largest_message = None;
    }

    pub(crate) fn consents(&self) -> u64 {
        self.consents
    }

    pub(crate) fn view(&self, now_seconds: i64) -> LimitsView {
        let today = clock::ist_day_number(now_seconds);
        let fresh = self.day == today;
        let consents = if fresh { self.consents } else { 0 };
        let rest_calls = if fresh { self.rest_calls } else { 0 };

        let rows = vec![
            LimitRow {
                key: "consents",
                label: "login consent generations",
                used: Metric::measured(consents),
                cap: CONSENTS_PER_DAY,
                window: "per day",
                source: Source::Observed,
                depletes: true,
            },
            LimitRow {
                key: "orders_per_second",
                label: "order legs sent",
                used: Metric::not_built(),
                cap: ORDERS_PER_SECOND,
                window: "per second",
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "orders_per_day",
                label: "order legs sent",
                used: Metric::not_built(),
                cap: ORDERS_PER_DAY,
                window: "per day",
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "data_per_second",
                label: "data API calls",
                used: Metric::not_built(),
                cap: DATA_PER_SECOND,
                window: "per second",
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "data_per_day",
                label: "data API calls",
                used: Metric::not_built(),
                cap: DATA_PER_DAY,
                window: "per day",
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "quotes_per_second",
                label: "quote API calls",
                used: Metric::measured(self.quotes_this_second.at(now_seconds)),
                cap: QUOTES_PER_SECOND,
                window: QUOTES_WINDOW,
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "non_trading_per_second",
                label: "non-trading API calls",
                used: Metric::measured(self.rest_this_second.at(now_seconds)),
                cap: NON_TRADING_PER_SECOND,
                window: "per second",
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "instruments_per_connection",
                label: "instruments subscribed",
                used: match self.subscribed {
                    Some(count) => Metric::measured(count),
                    None => Metric::waiting(),
                },
                cap: INSTRUMENTS_PER_CONNECTION,
                window: "per connection",
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "instruments_per_message",
                label: "largest subscribe message",
                used: match self.largest_message {
                    Some(count) => Metric::measured(count),
                    None => Metric::waiting(),
                },
                cap: INSTRUMENTS_PER_MESSAGE,
                window: "per message",
                source: Source::Documented,
                depletes: false,
            },
        ];

        LimitsView {
            trading_day: clock::iso_date(today),
            rows,
            order_polls: Metric::not_built(),
            total_polls: Metric::measured(rest_calls),
            orders_busiest_second: 0,
            throttled: Vec::new(),
            throttle_pause: format!(
                "{}s, {}",
                THROTTLE_PAUSE_SECONDS,
                crate::dhan::pacing::pause_evidence()
            ),
            telegram_failure: None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct OrderSecond {
    second: AtomicI64,
    count: AtomicU64,
}

impl OrderSecond {
    pub(crate) fn note(&self, second: i64) {
        if self.second.load(Ordering::Relaxed) == second {
            self.count.fetch_add(1, Ordering::Relaxed);
            return;
        }
        self.count.store(1, Ordering::Relaxed);
        self.second.store(second, Ordering::Release);
    }

    pub(crate) fn at(&self, second: i64) -> u64 {
        if self.second.load(Ordering::Acquire) == second {
            self.count.load(Ordering::Relaxed)
        } else {
            0
        }
    }
}

pub(crate) fn exhausted(used: u64, cap: u64) -> bool {
    used >= cap
}

#[cfg(test)]
#[path = "../../tests/metrics/limits.rs"]
mod tests;
