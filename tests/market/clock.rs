use super::*;

#[test]
fn the_ist_day_number_rolls_over_at_ist_midnight_not_utc_midnight() {
    let utc_midnight = 1_789_689_600;
    let ist_midnight = utc_midnight - IST_OFFSET_SECONDS;
    let day = ist_day_number(ist_midnight);
    assert_eq!(ist_day_number(ist_midnight + 1), day);
    assert_eq!(ist_day_number(ist_midnight + SECONDS_PER_DAY - 1), day);
    assert_eq!(ist_day_number(ist_midnight + SECONDS_PER_DAY), day + 1);
    assert_eq!(ist_day_number(ist_midnight - 1), day - 1);
}

#[test]
fn iso_date_and_day_number_round_trip() {
    for date in [
        "1970-01-01",
        "2000-02-29",
        "2026-09-20",
        "2026-12-31",
        "2027-01-01",
        "2100-03-01",
    ] {
        let day = day_number_of(date).unwrap();
        assert_eq!(iso_date(day), date, "round trip failed for {date}");
    }
}

#[test]
fn weekday_names_are_anchored_on_a_known_date() {
    assert_eq!(
        weekday_name(day_number_of("1970-01-01").unwrap()),
        "Thursday"
    );
    assert_eq!(
        weekday_name(day_number_of("2026-09-19").unwrap()),
        "Saturday"
    );
    assert_eq!(weekday_name(day_number_of("2026-09-20").unwrap()), "Sunday");
    assert_eq!(weekday_name(day_number_of("2026-09-21").unwrap()), "Monday");
}

#[test]
fn weekends_are_saturday_and_sunday_only() {
    let monday = day_number_of("2026-09-21").unwrap();
    let flags: Vec<bool> = (0..7).map(|offset| is_weekend(monday + offset)).collect();
    assert_eq!(
        flags,
        vec![false, false, false, false, false, true, true],
        "Monday through Sunday"
    );
}

#[test]
fn parse_iso_date_rejects_impossible_calendar_dates() {
    assert!(parse_iso_date("2026-02-29").is_err());
    assert!(parse_iso_date("2026-13-01").is_err());
    assert!(parse_iso_date("2026-00-10").is_err());
    assert!(parse_iso_date("2026-09-31").is_err());
    assert!(parse_iso_date("20260920").is_err());
    assert!(parse_iso_date("").is_err());
    assert!(parse_iso_date("2024-02-29").is_ok());
}

#[test]
fn describe_scales_from_seconds_to_days() {
    assert_eq!(describe(0), "0m 00s");
    assert_eq!(describe(59), "0m 59s");
    assert_eq!(describe(90), "1m 30s");
    assert_eq!(describe(3600), "1h 00m");
    assert_eq!(describe(23 * 3600 + 30 * 60), "23h 30m");
    assert_eq!(describe(SECONDS_PER_DAY + 3600), "1d 1h 00m");
    assert_eq!(describe(-5), "0m 00s");
}

#[test]
fn a_wait_already_past_is_no_wait_rather_than_five_hundred_billion_years() {
    assert_eq!(wait_of(-1), std::time::Duration::ZERO);
    assert_eq!(wait_of(i64::MIN), std::time::Duration::ZERO);
    assert_eq!(wait_of(0), std::time::Duration::ZERO);
    assert_eq!(wait_of(90), std::time::Duration::from_secs(90));
    assert_eq!(
        std::time::Duration::from_secs((-1_i64).cast_unsigned()),
        std::time::Duration::from_secs(u64::MAX),
        "the cast this replaces turns a second too late into forever"
    );
}
