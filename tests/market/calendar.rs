use super::*;

use crate::market::clock::day_number_of;

#[test]
fn weekends_are_not_trading_days() {
    let none = Holidays::none();
    assert!(is_trading_day(day_number_of("2026-09-18").unwrap(), &none));
    assert!(!is_trading_day(day_number_of("2026-09-19").unwrap(), &none));
    assert!(!is_trading_day(day_number_of("2026-09-20").unwrap(), &none));
    assert!(is_trading_day(day_number_of("2026-09-21").unwrap(), &none));
}

#[test]
fn a_configured_holiday_is_not_a_trading_day() {
    let monday = day_number_of("2026-09-21").unwrap();
    let holidays = Holidays::from_day_numbers([monday]);
    assert_eq!(holidays.len(), 1);
    assert!(!is_trading_day(monday, &holidays));
    assert!(is_trading_day(monday + 1, &holidays));
}

#[test]
fn next_trading_day_skips_the_weekend() {
    let none = Holidays::none();
    let friday = day_number_of("2026-09-18").unwrap();
    assert_eq!(next_trading_day(friday, &none), friday + 3);
}

#[test]
fn next_trading_day_skips_a_holiday_that_extends_a_weekend() {
    let friday = day_number_of("2026-09-18").unwrap();
    let holidays = Holidays::from_day_numbers([friday + 3]);
    assert_eq!(next_trading_day(friday, &holidays), friday + 4);
}

#[test]
fn next_trading_day_always_moves_forward_and_terminates() {
    let none = Holidays::none();
    let start = day_number_of("2026-09-18").unwrap();
    for offset in 0..14 {
        let day = start + offset;
        let next = next_trading_day(day, &none);
        assert!(next > day, "day {day} produced {next}");
        assert!(next <= day + 3, "gap larger than a weekend at {day}");
    }
}

fn special_session(opens: i64, closes: i64) -> Session {
    Session {
        opens_minute: opens,
        closes_minute: closes,
    }
}

#[test]
fn a_special_session_opens_a_weekend_and_a_special_holiday_closes_a_weekday() {
    let saturday = day_number_of("2026-10-03").unwrap();
    let monday = day_number_of("2026-10-05").unwrap();
    let special = Special::default()
        .add_session("2026-10-03", special_session(18 * 60 + 15, 19 * 60 + 15))
        .unwrap()
        .add_holiday("2026-10-05")
        .unwrap();
    let calendar = Holidays::none().with_special(&special);

    assert!(is_trading_day(saturday, &calendar));
    assert!(!is_trading_day(monday, &calendar));
    assert_eq!(next_trading_day(saturday - 1, &calendar), saturday);
}

#[test]
fn a_day_is_a_holiday_or_a_session_never_both_and_a_session_fits_the_day() {
    let holiday = Special::default().add_holiday("2026-10-05").unwrap();
    assert!(
        holiday
            .add_session("2026-10-05", special_session(10 * 60, 12 * 60))
            .is_err()
    );
    assert!(
        Special::default().add_holiday("2026-10-03").is_err(),
        "a Saturday is already closed"
    );
    assert!(
        Special::default()
            .add_session("2026-10-03", special_session(8 * 60, 12 * 60))
            .is_err(),
        "the morning login and universe build come first"
    );
    assert!(
        Special::default()
            .add_session("2026-10-03", special_session(23 * 60, 23 * 60 + 50))
            .is_err(),
        "the reset must fall before midnight"
    );
    assert!(
        Special::default()
            .add_session("2026-10-03", special_session(10 * 60, 10 * 60 + 5))
            .is_err(),
        "too short to trade"
    );
    assert_eq!(holiday.without("2026-10-05"), Special::default());
}
