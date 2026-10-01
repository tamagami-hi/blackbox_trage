use serde::Serialize;

use super::calendar::{self, Holidays};
use super::clock;

const LOGIN_OPENS_AT: i64 = 8 * 3600;
const LOGIN_CLOSES_AT: i64 = 8 * 3600 + 30 * 60;
const LOGIN_RETRY_RESERVE: i64 = 10 * 60;
const UNIVERSE_OPENS_AT: i64 = 8 * 3600 + 45 * 60;
const UNIVERSE_BUDGET_ENDS_AT: i64 = 8 * 3600 + 50 * 60;
const FEED_OPENS_AT: i64 = 9 * 3600 + 14 * 60;
const MARKET_OPENS_AT: i64 = 9 * 3600 + 15 * 60;
const ENTRIES_CLOSE_AT: i64 = 15 * 3600 + 20 * 60;
const MARKET_CLOSES_AT: i64 = 15 * 3600 + 30 * 60;

pub(crate) const OPEN_MINUTE: i64 = MARKET_OPENS_AT / 60;
pub(crate) const CLOSE_MINUTE: i64 = MARKET_CLOSES_AT / 60;
const FEED_CLOSES_AT: i64 = 15 * 3600 + 43 * 60;
const RESETS_AT: i64 = 15 * 3600 + 45 * 60;

pub(crate) const LOGIN_LABEL: &str = "08:00-08:30 IST";
pub(crate) const UNIVERSE_LABEL: &str = "08:45 IST";
pub(crate) const FEED_LABEL: &str = "09:14 IST";
pub(crate) const MARKET_LABEL: &str = "09:15-15:40 IST";
pub(crate) const ENTRIES_CLOSE_LABEL: &str = "15:20 IST";
pub(crate) const MARKET_CLOSE_LABEL: &str = "15:30 IST";
pub(crate) const FEED_CLOSE_LABEL: &str = "15:43 IST";
pub(crate) const RESET_LABEL: &str = "15:45 IST";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MarketState {
    ClosedWeekend,
    ClosedHoliday,
    PreOpen,
    Open,
    PostClose,
    Reset,
}

impl MarketState {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::ClosedWeekend => "closed, weekend",
            Self::ClosedHoliday => "closed, holiday",
            Self::PreOpen => "pre-open",
            Self::Open => "open",
            Self::PostClose => "post-close",
            Self::Reset => "reset",
        }
    }

    pub(crate) const fn is_tradeable(self) -> bool {
        matches!(self, Self::Open)
    }
}

pub(crate) fn state_at(unix_seconds: i64, holidays: &Holidays) -> MarketState {
    let day = clock::ist_day_number(unix_seconds);
    if clock::is_weekend(day) {
        return MarketState::ClosedWeekend;
    }
    if holidays.contains(day) {
        return MarketState::ClosedHoliday;
    }
    let second = clock::second_of_ist_day(unix_seconds);
    if second < MARKET_OPENS_AT {
        MarketState::PreOpen
    } else if second < MARKET_CLOSES_AT {
        MarketState::Open
    } else if second < RESETS_AT {
        MarketState::PostClose
    } else {
        MarketState::Reset
    }
}

pub(crate) fn login_window_open(unix_seconds: i64) -> bool {
    (LOGIN_OPENS_AT..LOGIN_CLOSES_AT).contains(&clock::second_of_ist_day(unix_seconds))
}

pub(crate) fn login_second_of_day(day_number: i64) -> i64 {
    let span = (LOGIN_CLOSES_AT - LOGIN_OPENS_AT - LOGIN_RETRY_RESERVE) as u64;
    LOGIN_OPENS_AT + (scatter(day_number) % span) as i64
}

pub(crate) fn seconds_until_scheduled_login(unix_seconds: i64) -> i64 {
    let scheduled = login_second_of_day(clock::ist_day_number(unix_seconds));
    (scheduled - clock::second_of_ist_day(unix_seconds)).max(0)
}

pub(crate) fn scheduled_login_label(unix_seconds: i64) -> String {
    let second = login_second_of_day(clock::ist_day_number(unix_seconds));
    format!(
        "{:02}:{:02}:{:02} IST",
        second / 3600,
        (second % 3600) / 60,
        second % 60
    )
}

fn scatter(day_number: i64) -> u64 {
    let mut value = (day_number as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub(crate) fn seconds_until_universe_phase(unix_seconds: i64) -> i64 {
    seconds_until_today(unix_seconds, UNIVERSE_OPENS_AT)
}

pub(crate) fn seconds_until_feed_phase(unix_seconds: i64) -> i64 {
    seconds_until_today(unix_seconds, FEED_OPENS_AT)
}

pub(crate) fn feed_window_open(unix_seconds: i64) -> bool {
    clock::second_of_ist_day(unix_seconds) < FEED_CLOSES_AT
}

pub(crate) fn after_hours(unix_seconds: i64) -> bool {
    clock::second_of_ist_day(unix_seconds) >= RESETS_AT
}

pub(crate) fn market_closed(unix_seconds: i64) -> bool {
    clock::second_of_ist_day(unix_seconds) >= MARKET_CLOSES_AT
}

pub(crate) fn seconds_until_feed_close(unix_seconds: i64) -> i64 {
    let second = clock::second_of_ist_day(unix_seconds);
    if second < FEED_CLOSES_AT {
        FEED_CLOSES_AT - second
    } else {
        clock::SECONDS_PER_DAY - second + FEED_CLOSES_AT
    }
}

pub(crate) fn feed_close_left_today(unix_seconds: i64) -> Option<i64> {
    let second = clock::second_of_ist_day(unix_seconds);
    (second < FEED_CLOSES_AT).then(|| FEED_CLOSES_AT - second)
}

pub(crate) fn universe_overrun_seconds(unix_seconds: i64) -> i64 {
    (clock::second_of_ist_day(unix_seconds) - UNIVERSE_BUDGET_ENDS_AT).max(0)
}

fn seconds_until_today(unix_seconds: i64, target: i64) -> i64 {
    (target - clock::second_of_ist_day(unix_seconds)).max(0)
}

pub(crate) fn login_window_passed(unix_seconds: i64) -> bool {
    clock::second_of_ist_day(unix_seconds) >= LOGIN_CLOSES_AT
}

pub(crate) fn seconds_until_login_open(unix_seconds: i64) -> i64 {
    let second = clock::second_of_ist_day(unix_seconds);
    if second < LOGIN_OPENS_AT {
        LOGIN_OPENS_AT - second
    } else {
        clock::SECONDS_PER_DAY - second + LOGIN_OPENS_AT
    }
}

pub(crate) fn seconds_left_in_login_window(unix_seconds: i64) -> i64 {
    if login_window_open(unix_seconds) {
        LOGIN_CLOSES_AT - clock::second_of_ist_day(unix_seconds)
    } else {
        0
    }
}

pub(crate) fn reset_due(unix_seconds: i64) -> bool {
    clock::second_of_ist_day(unix_seconds) >= RESETS_AT
}

pub(crate) fn seconds_until_reset(unix_seconds: i64) -> i64 {
    let second = clock::second_of_ist_day(unix_seconds);
    if second < RESETS_AT {
        RESETS_AT - second
    } else {
        clock::SECONDS_PER_DAY - second + RESETS_AT
    }
}

pub(crate) fn seconds_until_market_open(unix_seconds: i64) -> Option<i64> {
    let second = clock::second_of_ist_day(unix_seconds);
    (second < MARKET_OPENS_AT).then(|| MARKET_OPENS_AT - second)
}

pub(crate) fn entries_open(unix_seconds: i64) -> bool {
    (MARKET_OPENS_AT..ENTRIES_CLOSE_AT).contains(&clock::second_of_ist_day(unix_seconds))
}

pub(crate) fn seconds_until_entries_close(unix_seconds: i64) -> Option<i64> {
    let second = clock::second_of_ist_day(unix_seconds);
    (second < ENTRIES_CLOSE_AT).then(|| ENTRIES_CLOSE_AT - second)
}

pub(crate) fn seconds_until_market_close(unix_seconds: i64) -> Option<i64> {
    let second = clock::second_of_ist_day(unix_seconds);
    (second < MARKET_CLOSES_AT).then(|| MARKET_CLOSES_AT - second)
}

pub(crate) fn seconds_until_next_market_open(unix_seconds: i64, holidays: &Holidays) -> i64 {
    let day = clock::ist_day_number(unix_seconds);
    let second = clock::second_of_ist_day(unix_seconds);
    if calendar::is_trading_day(day, holidays) && second < MARKET_OPENS_AT {
        return MARKET_OPENS_AT - second;
    }
    let next = calendar::next_trading_day(day, holidays);
    (next - day) * clock::SECONDS_PER_DAY - second + MARKET_OPENS_AT
}

pub(crate) fn next_trading_day_iso(unix_seconds: i64, holidays: &Holidays) -> String {
    let day = clock::ist_day_number(unix_seconds);
    let second = clock::second_of_ist_day(unix_seconds);
    let target = if calendar::is_trading_day(day, holidays) && second < MARKET_CLOSES_AT {
        day
    } else {
        calendar::next_trading_day(day, holidays)
    };
    format!(
        "{} ({})",
        clock::iso_date(target),
        clock::weekday_name(target)
    )
}

#[cfg(test)]
#[path = "../../tests/market/session.rs"]
mod tests;
