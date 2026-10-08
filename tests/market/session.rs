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

#[test]
fn the_scheduled_login_lands_inside_the_window_and_leaves_room_to_retry() {
    let first = day_number_of("2026-09-21").unwrap();
    for day in first..first + 400 {
        let second = login_second_of_day(day);
        assert!(
            (8 * 3600..8 * 3600 + 20 * 60).contains(&second),
            "day {day} scheduled {second}, which must sit inside 08:00-08:20 so five attempts \
             still fit before the window closes at 08:30"
        );
    }
}

#[test]
fn the_scheduled_login_moves_day_to_day_but_never_within_a_day() {
    let first = day_number_of("2026-09-21").unwrap();
    let seconds: Vec<i64> = (first..first + 30).map(login_second_of_day).collect();

    assert!(
        seconds.windows(2).any(|pair| pair[0] != pair[1]),
        "a fixed second every morning is the signature the randomisation exists to remove"
    );
    let distinct: std::collections::BTreeSet<i64> = seconds.iter().copied().collect();
    assert!(
        distinct.len() > 25,
        "thirty days produced only {} distinct times",
        distinct.len()
    );
    assert_eq!(
        login_second_of_day(first),
        login_second_of_day(first),
        "the time must not move across a restart on the same day"
    );
}

#[test]
fn the_countdown_to_the_scheduled_login_reaches_zero_once_it_is_due() {
    let day = day_number_of(MONDAY).unwrap();
    let scheduled = login_second_of_day(day);
    let midnight = day * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS;

    assert_eq!(
        seconds_until_scheduled_login(midnight + scheduled - 90),
        90,
        "the wait is the gap to today's scheduled second"
    );
    assert_eq!(seconds_until_scheduled_login(midnight + scheduled), 0);
    assert_eq!(
        seconds_until_scheduled_login(midnight + scheduled + 120),
        0,
        "once the scheduled second has passed the login is due now, not tomorrow"
    );
}

#[test]
fn the_universe_and_feed_phases_wait_for_their_hour_and_then_stop_waiting() {
    assert_eq!(
        seconds_until_universe_phase(at(MONDAY, 8, 30, 0)),
        15 * 60,
        "the instrument download waits for 08:45"
    );
    assert_eq!(seconds_until_universe_phase(at(MONDAY, 8, 45, 0)), 0);
    assert_eq!(
        seconds_until_universe_phase(at(MONDAY, 11, 0, 0)),
        0,
        "a restart after the hour must build the universe now, not sleep until tomorrow"
    );

    assert_eq!(
        seconds_until_feed_phase(at(MONDAY, 8, 50, 0)),
        24 * 60,
        "the spot poll waits for 09:14"
    );
    assert_eq!(seconds_until_feed_phase(at(MONDAY, 9, 14, 0)), 0);
    assert_eq!(
        seconds_until_feed_phase(at(MONDAY, 9, 20, 0)),
        0,
        "a restart after the open must poll and subscribe immediately"
    );
}

#[test]
fn the_feed_phase_starts_before_the_market_opens() {
    assert!(
        seconds_until_feed_phase(at(MONDAY, 9, 14, 0)) == 0
            && state_at(at(MONDAY, 9, 14, 0), &Holidays::default()) == MarketState::PreOpen,
        "the socket must be subscribed while the market is still pre-open, or the first trades \
         of the day arrive before anything is listening"
    );
    assert_eq!(
        state_at(at(MONDAY, 9, 15, 0), &Holidays::default()),
        MarketState::Open
    );
}

#[test]
fn the_universe_budget_reports_an_overrun_only_after_it_is_spent() {
    assert_eq!(universe_overrun_seconds(at(MONDAY, 8, 49, 59)), 0);
    assert_eq!(universe_overrun_seconds(at(MONDAY, 8, 50, 0)), 0);
    assert_eq!(universe_overrun_seconds(at(MONDAY, 8, 51, 30)), 90);
}

#[test]
fn the_feed_window_closes_at_fifteen_forty_three_and_stays_closed_all_evening() {
    assert!(feed_window_open(at(MONDAY, 9, 14, 0)));
    assert!(feed_window_open(at(MONDAY, 15, 30, 0)));
    assert!(
        feed_window_open(at(MONDAY, 15, 42, 59)),
        "the socket stays open through the last second before the cut"
    );
    assert!(!feed_window_open(at(MONDAY, 15, 43, 0)));
    assert!(
        !feed_window_open(at(MONDAY, 15, 46, 0)),
        "the end-of-day reset must not reopen the feed a minute later"
    );
    assert!(!feed_window_open(at(MONDAY, 23, 59, 59)));
    assert!(
        feed_window_open(at(MONDAY, 0, 0, 0)),
        "midnight is a new day, so the window is open again and the morning schedule decides \
         when the socket is built"
    );
}

#[test]
fn the_feed_close_countdown_rolls_to_tomorrow_once_it_has_passed() {
    assert_eq!(
        seconds_until_feed_close(at(MONDAY, 9, 14, 0)),
        6 * 3600 + 29 * 60,
        "a socket opened at the feed phase has six and a half hours to run"
    );
    assert_eq!(seconds_until_feed_close(at(MONDAY, 15, 42, 0)), 60);
    assert_eq!(
        seconds_until_feed_close(at(MONDAY, 15, 43, 0)),
        clock::SECONDS_PER_DAY,
        "at the cut itself the next cut is a whole day away"
    );
    assert_eq!(
        seconds_until_feed_close(at(MONDAY, 16, 0, 0)),
        23 * 3600 + 43 * 60
    );
}

#[test]
fn the_feed_closes_before_the_end_of_day_reset_releases_the_universe() {
    let cut = at(MONDAY, 15, 43, 0);
    assert!(
        !reset_due(cut),
        "the socket must be closed first; a reset that ran first would clear the universe out \
         from under an open subscription"
    );
    assert_eq!(
        seconds_until_reset(cut),
        2 * 60,
        "two minutes separate the close from the reset, which is the room the drain has"
    );
}

#[test]
fn the_feed_close_countdown_never_returns_zero_or_negative() {
    for minute in 0..(24 * 60) {
        let wait = seconds_until_feed_close(at(MONDAY, minute / 60, minute % 60, 0));
        assert!(
            wait > 0 && wait <= clock::SECONDS_PER_DAY,
            "minute {minute} produced {wait}, and a zero would fire the deadline immediately"
        );
    }
}

#[test]
fn housekeeping_waits_until_the_feed_has_closed() {
    assert!(!after_hours(at("2026-10-01", 9, 15, 0)));
    assert!(!after_hours(at("2026-10-01", 15, 30, 0)));
    assert!(!after_hours(at("2026-10-01", 15, 44, 59)));
    assert!(after_hours(at("2026-10-01", 15, 45, 0)));
    assert!(after_hours(at("2026-10-01", 23, 59, 59)));
}

#[test]
fn a_special_session_shifts_the_day_close_so_the_profiles_minutes_keep_their_meaning() {
    use crate::market::calendar::{Session, Special};
    let special = Special::default()
        .add_session(
            "2026-10-03",
            Session {
                opens_minute: 18 * 60 + 15,
                closes_minute: 19 * 60 + 15,
            },
        )
        .unwrap();
    let calendar = std::sync::Arc::new(Holidays::none().with_special(&special));
    crate::market::calendar::install(std::sync::Arc::clone(&calendar));
    let saturday = clock::day_began_ms("2026-10-03").unwrap() / 1_000;
    let at = |hours: i64, minutes: i64| saturday + hours * 3_600 + minutes * 60;

    assert_eq!(state_at(at(18, 0), &calendar), MarketState::PreOpen);
    assert_eq!(state_at(at(18, 30), &calendar), MarketState::Open);
    assert_eq!(state_at(at(19, 20), &calendar), MarketState::PostClose);
    assert_eq!(
        session_minute(at(18, 55)),
        15 * 60 + 10,
        "twenty minutes before this session's close reads as the regular 15:10"
    );
    assert!(entries_open(at(18, 30)));
    assert!(
        !entries_open(at(19, 6)),
        "entries close ten minutes before the close"
    );
    crate::market::calendar::install(std::sync::Arc::new(Holidays::none()));
}

#[test]
fn the_feed_window_never_opens_on_a_weekend() {
    let none = Holidays::none();
    for date in ["2026-09-19", "2026-09-20"] {
        for (hour, minute) in [(0, 0), (8, 50), (9, 14), (10, 0), (15, 42)] {
            assert!(
                !feed_window_open_with(at(date, hour, minute, 0), &none),
                "{date} {hour:02}:{minute:02} opened a feed window on a weekend, so the engine \
                 would download the instrument master and subscribe to a silent socket"
            );
        }
    }
}

#[test]
fn the_feed_window_runs_from_midnight_to_the_cut_on_a_trading_day() {
    let none = Holidays::none();
    assert!(feed_window_open_with(at(MONDAY, 0, 0, 0), &none));
    assert!(feed_window_open_with(at(MONDAY, 10, 0, 0), &none));
    assert!(feed_window_open_with(at(MONDAY, 15, 42, 59), &none));
    assert!(!feed_window_open_with(at(MONDAY, 15, 43, 0), &none));
    assert!(!feed_window_open_with(at(MONDAY, 23, 59, 59), &none));
}

#[test]
fn a_special_holiday_closes_the_feed_window_like_a_weekend() {
    let holidays = Holidays::from_day_numbers([day_number_of(MONDAY).unwrap()]);
    for (hour, minute) in [(8, 50), (10, 0), (15, 0)] {
        assert!(!feed_window_open_with(
            at(MONDAY, hour, minute, 0),
            &holidays
        ));
    }
    assert!(
        feed_window_open_with(at("2026-09-22", 10, 0, 0), &holidays),
        "the day after the holiday is an ordinary trading day"
    );
}

#[test]
fn a_special_session_opens_the_feed_window_on_a_weekend_and_its_cut_follows_the_session() {
    use crate::market::calendar::{Session, Special};
    let special = Special::default()
        .add_session(
            "2026-09-19",
            Session {
                opens_minute: 9 * 60 + 15,
                closes_minute: 15 * 60 + 30,
            },
        )
        .expect("a session on a Saturday");
    let holidays = Holidays::none().with_special(&special);

    assert!(feed_window_open_with(at("2026-09-19", 10, 0, 0), &holidays));
    assert!(!feed_window_open_with(
        at("2026-09-19", 15, 43, 0),
        &holidays
    ));
    assert!(
        !feed_window_open_with(at("2026-09-20", 10, 0, 0), &holidays),
        "the Sunday after it is still a weekend"
    );
}

#[test]
fn a_login_window_is_missed_only_on_a_day_the_engine_needed_the_login_for() {
    let none = Holidays::none();
    assert!(login_window_missed(at(MONDAY, 9, 0, 0), &none));
    assert!(login_window_missed(at(MONDAY, 23, 59, 59), &none));
    assert!(
        !login_window_missed(at(MONDAY, 7, 0, 0), &none),
        "before the window nothing is missed yet"
    );
    assert!(
        !login_window_missed(at(MONDAY, 8, 15, 0), &none),
        "inside the window the login is still due"
    );
}

#[test]
fn a_weekend_or_a_holiday_never_reads_as_a_missed_login() {
    let none = Holidays::none();
    for date in ["2026-09-19", "2026-09-20"] {
        assert!(
            !login_window_missed(at(date, 9, 0, 0), &none),
            "{date} raised \"no login ran today\" on a day nothing downstream starts anyway"
        );
    }
    let holidays = Holidays::from_day_numbers([day_number_of(MONDAY).unwrap()]);
    assert!(!login_window_missed(at(MONDAY, 9, 0, 0), &holidays));
}

#[test]
fn a_special_session_on_a_weekend_makes_a_missed_login_matter_again() {
    use crate::market::calendar::{Session, Special};
    let special = Special::default()
        .add_session(
            "2026-09-19",
            Session {
                opens_minute: 9 * 60 + 15,
                closes_minute: 15 * 60 + 30,
            },
        )
        .expect("a session on a Saturday");
    let holidays = Holidays::none().with_special(&special);

    assert!(login_window_missed(at("2026-09-19", 9, 0, 0), &holidays));
    assert!(!login_window_missed(at("2026-09-20", 9, 0, 0), &holidays));
}
