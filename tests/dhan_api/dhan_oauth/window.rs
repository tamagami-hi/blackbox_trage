use super::*;

const IST_MIDNIGHT_UTC: i64 = 1_789_689_600 - IST_OFFSET_SECONDS;

fn at_ist(hour: i64, minute: i64, second: i64) -> i64 {
    IST_MIDNIGHT_UTC + hour * 3600 + minute * 60 + second
}

#[test]
fn the_window_opens_at_eight_and_closes_at_eight_thirty_ist() {
    assert!(!is_open(at_ist(7, 59, 59)));
    assert!(is_open(at_ist(8, 0, 0)));
    assert!(is_open(at_ist(8, 15, 0)));
    assert!(is_open(at_ist(8, 29, 59)));
    assert!(!is_open(at_ist(8, 30, 0)));
    assert!(!is_open(at_ist(9, 15, 0)));
    assert!(!is_open(at_ist(0, 0, 0)));
}

#[test]
fn seconds_until_open_counts_forward_within_the_same_day() {
    assert_eq!(seconds_until_open(at_ist(7, 0, 0)), 3600);
    assert_eq!(seconds_until_open(at_ist(7, 59, 30)), 30);
    assert_eq!(seconds_until_open(at_ist(0, 0, 0)), 8 * 3600);
}

#[test]
fn seconds_until_open_rolls_to_tomorrow_once_the_window_has_passed() {
    assert_eq!(seconds_until_open(at_ist(8, 30, 0)), 23 * 3600 + 30 * 60);
    assert_eq!(seconds_until_open(at_ist(9, 0, 0)), 23 * 3600);
    assert_eq!(seconds_until_open(at_ist(23, 59, 59)), 8 * 3600 + 1);
}

#[test]
fn seconds_until_open_never_returns_zero_or_a_negative_wait() {
    for minute in 0..(24 * 60) {
        let wait = seconds_until_open(at_ist(minute / 60, minute % 60, 0));
        assert!(
            wait > 0 && wait <= SECONDS_PER_DAY,
            "minute {minute} produced a wait of {wait}"
        );
    }
}

#[test]
fn seconds_left_is_the_remaining_window_when_open_and_zero_otherwise() {
    assert_eq!(seconds_left(at_ist(8, 0, 0)), 30 * 60);
    assert_eq!(seconds_left(at_ist(8, 29, 0)), 60);
    assert_eq!(seconds_left(at_ist(7, 59, 59)), 0);
    assert_eq!(seconds_left(at_ist(8, 30, 0)), 0);
    assert_eq!(seconds_left(at_ist(14, 0, 0)), 0);
}

#[test]
fn a_whole_day_of_minutes_is_open_for_exactly_thirty_of_them() {
    let open = (0..(24 * 60))
        .filter(|minute| is_open(at_ist(minute / 60, minute % 60, 0)))
        .count();
    assert_eq!(open, 30);
}

#[test]
fn the_ist_day_number_rolls_over_at_ist_midnight_not_utc_midnight() {
    let midnight = ist_day_number(at_ist(0, 0, 0));
    assert_eq!(ist_day_number(at_ist(0, 0, 1)), midnight);
    assert_eq!(ist_day_number(at_ist(8, 15, 0)), midnight);
    assert_eq!(ist_day_number(at_ist(18, 30, 0)), midnight);
    assert_eq!(ist_day_number(at_ist(23, 59, 59)), midnight);
    assert_eq!(ist_day_number(at_ist(24, 0, 0)), midnight + 1);
    assert_eq!(ist_day_number(at_ist(0, 0, 0) - 1), midnight - 1);
}

#[test]
fn every_minute_of_one_ist_day_shares_a_single_day_number() {
    let numbers: std::collections::BTreeSet<i64> = (0..(24 * 60))
        .map(|minute| ist_day_number(at_ist(minute / 60, minute % 60, 0)))
        .collect();
    assert_eq!(numbers.len(), 1);
}

#[test]
fn a_whole_window_shares_the_day_number_that_gates_the_budget() {
    let expected = ist_day_number(at_ist(8, 0, 0));
    for second in 0..(30 * 60) {
        assert_eq!(ist_day_number(at_ist(8, 0, 0) + second), expected);
    }
    assert_eq!(ist_day_number(at_ist(8, 0, 0) + 86_400), expected + 1);
}

#[test]
fn describe_reads_as_hours_and_minutes_or_minutes_and_seconds() {
    assert_eq!(describe(0), "0m 00s");
    assert_eq!(describe(59), "0m 59s");
    assert_eq!(describe(90), "1m 30s");
    assert_eq!(describe(3600), "1h 00m");
    assert_eq!(describe(23 * 3600 + 30 * 60), "23h 30m");
    assert_eq!(describe(-5), "0m 00s");
}
