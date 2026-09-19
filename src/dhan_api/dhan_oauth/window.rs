use std::time::{SystemTime, UNIX_EPOCH};

const IST_OFFSET_SECONDS: i64 = 5 * 3600 + 1800;
const SECONDS_PER_DAY: i64 = 86_400;
const OPENS_AT_SECOND: i64 = 8 * 3600;
const CLOSES_AT_SECOND: i64 = 8 * 3600 + 30 * 60;

pub(crate) const LABEL: &str = "08:00-08:30 IST";

pub(super) fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

pub(super) fn second_of_ist_day(unix_seconds: i64) -> i64 {
    (unix_seconds + IST_OFFSET_SECONDS).rem_euclid(SECONDS_PER_DAY)
}

pub(super) fn ist_day_number(unix_seconds: i64) -> i64 {
    (unix_seconds + IST_OFFSET_SECONDS).div_euclid(SECONDS_PER_DAY)
}

pub(super) fn is_open(unix_seconds: i64) -> bool {
    (OPENS_AT_SECOND..CLOSES_AT_SECOND).contains(&second_of_ist_day(unix_seconds))
}

pub(super) fn seconds_until_open(unix_seconds: i64) -> i64 {
    let second = second_of_ist_day(unix_seconds);
    if second < OPENS_AT_SECOND {
        OPENS_AT_SECOND - second
    } else {
        SECONDS_PER_DAY - second + OPENS_AT_SECOND
    }
}

pub(super) fn seconds_left(unix_seconds: i64) -> i64 {
    if is_open(unix_seconds) {
        CLOSES_AT_SECOND - second_of_ist_day(unix_seconds)
    } else {
        0
    }
}

pub(super) fn describe(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes}m {:02}s", seconds % 60)
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/dhan_oauth/window.rs"]
mod tests;
