use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

pub(crate) const IST_OFFSET_SECONDS: i64 = 5 * 3600 + 1800;
pub(crate) const SECONDS_PER_DAY: i64 = 86_400;

const WEEKDAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

pub(crate) fn elapsed_us(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX)
}

pub(crate) fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

pub(crate) fn second_of_ist_day(unix_seconds: i64) -> i64 {
    (unix_seconds + IST_OFFSET_SECONDS).rem_euclid(SECONDS_PER_DAY)
}

pub(crate) const fn ist_day_number(unix_seconds: i64) -> i64 {
    (unix_seconds + IST_OFFSET_SECONDS).div_euclid(SECONDS_PER_DAY)
}

pub(crate) fn weekday(day_number: i64) -> usize {
    (day_number + 4).rem_euclid(7) as usize
}

pub(crate) fn weekday_name(day_number: i64) -> &'static str {
    WEEKDAY_NAMES[weekday(day_number)]
}

pub(crate) fn is_weekend(day_number: i64) -> bool {
    matches!(weekday(day_number), 0 | 6)
}

pub(crate) fn iso_date(day_number: i64) -> String {
    let (year, month, day) = civil_from_days(day_number);
    format!("{year:04}-{month:02}-{day:02}")
}

pub(crate) fn day_began_ms(day: &str) -> Result<i64> {
    Ok((day_number_of(day)? * SECONDS_PER_DAY - IST_OFFSET_SECONDS) * 1_000)
}

pub(crate) const fn ist_day_began_ms(unix_ms: i64) -> i64 {
    (ist_day_number(unix_ms.div_euclid(1_000)) * SECONDS_PER_DAY - IST_OFFSET_SECONDS) * 1_000
}

pub(crate) fn wait_of(seconds: i64) -> std::time::Duration {
    std::time::Duration::from_secs(u64::try_from(seconds).unwrap_or(0))
}

pub(crate) fn ist_today() -> Result<String> {
    let unix_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is set before the Unix epoch")?
        .as_secs() as i64;
    Ok(iso_date(ist_day_number(unix_seconds)))
}

pub(crate) fn describe(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let days = seconds / SECONDS_PER_DAY;
    let hours = (seconds % SECONDS_PER_DAY) / 3600;
    let minutes = (seconds % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes:02}m")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes}m {:02}s", seconds % 60)
    }
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted = days_since_epoch + 719_468;
    let era = if shifted >= 0 {
        shifted / 146_097
    } else {
        (shifted - 146_096) / 146_097
    };
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_position = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_position + 2) / 5 + 1;
    let month = if month_position < 10 {
        month_position + 3
    } else {
        month_position - 9
    };

    (if month <= 2 { year + 1 } else { year }, month, day)
}

pub(crate) fn parse_iso_date(value: &str) -> Result<(i64, i64, i64)> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        anyhow::bail!("expected YYYY-MM-DD, received {value:?}");
    }

    let number = |from: usize, to: usize| -> Result<i64> {
        value[from..to]
            .parse::<i64>()
            .with_context(|| format!("expected YYYY-MM-DD, received {value:?}"))
    };
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let day = number(8, 10)?;

    if !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        anyhow::bail!("expected a real calendar date, received {value:?}");
    }
    Ok((year, month, day))
}

pub(crate) fn day_number_of(value: &str) -> Result<i64> {
    let (year, month, day) = parse_iso_date(value)?;
    Ok(days_from_civil(year, month, day))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_position = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_position + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[cfg(test)]
#[path = "../../tests/market/clock.rs"]
mod tests;
