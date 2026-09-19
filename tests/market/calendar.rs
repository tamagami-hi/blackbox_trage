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
