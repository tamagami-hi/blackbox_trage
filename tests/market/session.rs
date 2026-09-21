use super::*;

use crate::market::clock::day_number_of;

const MONDAY: &str = "2026-09-21";

fn at(date: &str, hour: i64, minute: i64, second: i64) -> i64 {
    day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS
        + hour * 3600
        + minute * 60
        + second
}

#[test]
fn the_login_window_opens_at_eight_and_closes_at_eight_thirty() {
    assert!(!login_window_open(at(MONDAY, 7, 59, 59)));
    assert!(login_window_open(at(MONDAY, 8, 0, 0)));
    assert!(login_window_open(at(MONDAY, 8, 29, 59)));
    assert!(!login_window_open(at(MONDAY, 8, 30, 0)));
    assert!(!login_window_open(at(MONDAY, 9, 15, 0)));
}

#[test]
fn the_window_counts_as_passed_only_after_it_closes() {
    assert!(
        !login_window_passed(at(MONDAY, 0, 0, 0)),
        "before the window a same-day refresh is still owed, so it must not read as passed"
    );
    assert!(!login_window_passed(at(MONDAY, 7, 59, 59)));
    assert!(
        !login_window_passed(at(MONDAY, 8, 15, 0)),
        "inside the window the refresh is still due"
    );
    assert!(login_window_passed(at(MONDAY, 8, 30, 0)));
    assert!(login_window_passed(at(MONDAY, 15, 30, 0)));
    assert!(login_window_passed(at(MONDAY, 23, 59, 59)));
}

#[test]
fn seconds_until_login_open_counts_forward_then_rolls_to_tomorrow() {
    assert_eq!(seconds_until_login_open(at(MONDAY, 7, 0, 0)), 3600);
    assert_eq!(seconds_until_login_open(at(MONDAY, 0, 0, 0)), 8 * 3600);
    assert_eq!(
        seconds_until_login_open(at(MONDAY, 8, 30, 0)),
        23 * 3600 + 30 * 60
    );
    assert_eq!(
        seconds_until_login_open(at(MONDAY, 23, 59, 59)),
        8 * 3600 + 1
    );
}

#[test]
fn seconds_until_login_open_never_returns_zero_or_negative() {
    for minute in 0..(24 * 60) {
        let wait = seconds_until_login_open(at(MONDAY, minute / 60, minute % 60, 0));
        assert!(
            wait > 0 && wait <= clock::SECONDS_PER_DAY,
            "minute {minute} produced {wait}"
        );
    }
}

#[test]
fn seconds_left_in_the_login_window_is_zero_outside_it() {
    assert_eq!(seconds_left_in_login_window(at(MONDAY, 8, 0, 0)), 30 * 60);
    assert_eq!(seconds_left_in_login_window(at(MONDAY, 8, 29, 0)), 60);
    assert_eq!(seconds_left_in_login_window(at(MONDAY, 7, 59, 59)), 0);
    assert_eq!(seconds_left_in_login_window(at(MONDAY, 8, 30, 0)), 0);
}

#[test]
fn exactly_thirty_minutes_of_a_day_are_inside_the_login_window() {
    let open = (0..(24 * 60))
        .filter(|minute| login_window_open(at(MONDAY, minute / 60, minute % 60, 0)))
        .count();
    assert_eq!(open, 30);
}

#[test]
fn market_state_walks_a_trading_day_in_order() {
    let none = Holidays::none();
    assert_eq!(state_at(at(MONDAY, 0, 0, 0), &none), MarketState::PreOpen);
    assert_eq!(state_at(at(MONDAY, 8, 15, 0), &none), MarketState::PreOpen);
    assert_eq!(state_at(at(MONDAY, 9, 14, 59), &none), MarketState::PreOpen);
    assert_eq!(state_at(at(MONDAY, 9, 15, 0), &none), MarketState::Open);
    assert_eq!(state_at(at(MONDAY, 15, 29, 59), &none), MarketState::Open);
    assert_eq!(
        state_at(at(MONDAY, 15, 30, 0), &none),
        MarketState::PostClose
    );
    assert_eq!(
        state_at(at(MONDAY, 15, 44, 59), &none),
        MarketState::PostClose
    );
    assert_eq!(state_at(at(MONDAY, 15, 45, 0), &none), MarketState::Reset);
    assert_eq!(state_at(at(MONDAY, 23, 59, 59), &none), MarketState::Reset);
}

#[test]
fn only_open_is_tradeable() {
    let none = Holidays::none();
    assert!(state_at(at(MONDAY, 10, 0, 0), &none).is_tradeable());
    for state in [
        MarketState::ClosedWeekend,
        MarketState::ClosedHoliday,
        MarketState::PreOpen,
        MarketState::PostClose,
        MarketState::Reset,
    ] {
        assert!(!state.is_tradeable(), "{} must not trade", state.label());
    }
}

#[test]
fn weekends_and_holidays_override_the_clock() {
    let none = Holidays::none();
    assert_eq!(
        state_at(at("2026-09-19", 10, 0, 0), &none),
        MarketState::ClosedWeekend
    );
    assert_eq!(
        state_at(at("2026-09-20", 10, 0, 0), &none),
        MarketState::ClosedWeekend
    );
    let holidays = Holidays::from_day_numbers([day_number_of(MONDAY).unwrap()]);
    assert_eq!(
        state_at(at(MONDAY, 10, 0, 0), &holidays),
        MarketState::ClosedHoliday
    );
}

#[test]
fn reset_is_due_only_after_fifteen_forty_five() {
    assert!(!reset_due(at(MONDAY, 15, 44, 59)));
    assert!(reset_due(at(MONDAY, 15, 45, 0)));
    assert!(reset_due(at(MONDAY, 23, 0, 0)));
    assert!(!reset_due(at(MONDAY, 0, 0, 0)));
}

#[test]
fn next_market_open_is_today_before_the_bell_and_tomorrow_after_it() {
    let none = Holidays::none();
    assert_eq!(
        seconds_until_next_market_open(at(MONDAY, 9, 0, 0), &none),
        15 * 60
    );
    assert_eq!(
        seconds_until_next_market_open(at(MONDAY, 16, 0, 0), &none),
        clock::SECONDS_PER_DAY - 16 * 3600 + 9 * 3600 + 15 * 60
    );
}

#[test]
fn next_market_open_crosses_a_weekend_from_friday_evening() {
    let none = Holidays::none();
    let friday_evening = at("2026-09-18", 16, 0, 0);
    let wait = seconds_until_next_market_open(friday_evening, &none);
    assert_eq!(
        wait,
        3 * clock::SECONDS_PER_DAY - 16 * 3600 + 9 * 3600 + 15 * 60
    );
}

#[test]
fn next_trading_day_names_today_during_a_session_and_tomorrow_after_it() {
    let none = Holidays::none();
    assert_eq!(
        next_trading_day_iso(at(MONDAY, 10, 0, 0), &none),
        "2026-09-21 (Monday)"
    );
    assert_eq!(
        next_trading_day_iso(at(MONDAY, 16, 0, 0), &none),
        "2026-09-22 (Tuesday)"
    );
    assert_eq!(
        next_trading_day_iso(at("2026-09-18", 16, 0, 0), &none),
        "2026-09-21 (Monday)"
    );
}
