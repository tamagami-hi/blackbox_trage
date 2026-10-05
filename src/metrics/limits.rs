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
pub(crate) struct CategoryRow {
    pub(crate) category: &'static str,
    pub(crate) per_second: u64,
    pub(crate) granted_today: u64,
    pub(crate) busiest_second: u64,
    pub(crate) throttled_today: u64,
    pub(crate) last_throttled_at_ms: Option<i64>,
    pub(crate) pauses: bool,
}

const fn per_second(bucket: Bucket) -> u64 {
    match bucket {
        Bucket::Order => ORDERS_PER_SECOND,
        Bucket::Data => DATA_PER_SECOND,
        Bucket::Quote | Bucket::HelperQuote => QUOTES_PER_SECOND,
        Bucket::NonTrading | Bucket::HelperNonTrading => NON_TRADING_PER_SECOND,
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LimitsView {
    pub(crate) trading_day: String,
    pub(crate) rows: Vec<LimitRow>,
    pub(crate) order_polls: Metric<u64>,
    pub(crate) total_polls: Metric<u64>,
    pub(crate) orders_busiest_second: u64,
    pub(crate) categories: Vec<CategoryRow>,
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

    pub(crate) fn with_api(mut self, usage: ApiUsage, helper: bool) -> Self {
        let data = usage.of(Bucket::Data);
        let quote = usage.of(Bucket::Quote);
        let non_trading = usage.of(Bucket::NonTrading);
        for row in &mut self.rows {
            match row.key {
                "data_per_second" => row.used = Metric::measured(data.granted_this_second),
                "data_per_day" => row.used = Metric::measured(data.granted_today),
                "quotes_per_second" => row.used = Metric::measured(quote.granted_this_second),
                "non_trading_per_second" => {
                    row.used = Metric::measured(non_trading.granted_this_second);
                }
                _ => {}
            }
        }
        if helper {
            self.share_with_helper(&usage);
        }
        self.order_polls = Metric::measured(usage.order_polls_today);
        self.total_polls = Metric::measured(
            usage
                .categories
                .iter()
                .map(|category| category.granted_today)
                .sum(),
        );
        self.categories = Bucket::ALL
            .iter()
            .map(|bucket| {
                let category = usage.of(*bucket);
                CategoryRow {
                    category: bucket.label(),
                    per_second: per_second(*bucket),
                    granted_today: category.granted_today,
                    busiest_second: category.busiest_second,
                    throttled_today: category.throttled_today,
                    last_throttled_at_ms: category.last_throttled_s.map(|second| second * 1_000),
                    pauses: bucket.pauses_on_throttle(),
                }
            })
            .collect();
        self
    }
}

const SHARED_WITH_HELPER: [(&str, &str, &str, &str, Bucket); 2] = [
    (
        "quotes_per_second",
        "quote API calls, trading account",
        "helper_quotes_per_second",
        "quote API calls, helper account",
        Bucket::HelperQuote,
    ),
    (
        "non_trading_per_second",
        "non-trading API calls, trading account",
        "helper_non_trading_per_second",
        "non-trading API calls, helper account",
        Bucket::HelperNonTrading,
    ),
];

impl LimitsView {
    fn share_with_helper(&mut self, usage: &ApiUsage) {
        for (key, trading, helper_key, helper_label, bucket) in SHARED_WITH_HELPER {
            let Some(at) = self.rows.iter().position(|row| row.key == key) else {
                continue;
            };
            let helper_row = LimitRow {
                key: helper_key,
                label: helper_label,
                used: Metric::measured(usage.of(bucket).granted_this_second),
                ..self.rows[at].clone()
            };
            self.rows[at].label = trading;
            self.rows.insert(at + 1, helper_row);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Limits {
    day: i64,
    consents: u64,
    subscribed: Option<u64>,
    largest_message: Option<u64>,
}

impl Limits {
    fn roll(&mut self, now_seconds: i64) {
        let today = clock::ist_day_number(now_seconds);
        if self.day != today {
            self.day = today;
            self.consents = 0;
        }
    }

    pub(crate) fn record_consent(&mut self, now_seconds: i64) {
        self.roll(now_seconds);
        self.consents += 1;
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
                used: Metric::not_built(),
                cap: QUOTES_PER_SECOND,
                window: QUOTES_WINDOW,
                source: Source::Documented,
                depletes: true,
            },
            LimitRow {
                key: "non_trading_per_second",
                label: "non-trading API calls",
                used: Metric::not_built(),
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
            total_polls: Metric::not_built(),
            orders_busiest_second: 0,
            categories: Vec::new(),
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
