use super::*;
use crate::control::algorithms::AlgorithmSettings;
use crate::control::switches::Switch;
use crate::market::calendar::{Session, Special};
use crate::market::clock::{self, day_number_of};

const MONDAY: &str = "2026-10-05";
const SATURDAY: &str = "2026-10-03";

fn at(date: &str, hour: i64, minute: i64, second: i64) -> i64 {
    day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS
        + hour * 3600
        + minute * 60
        + second
}

fn settings(on: bool, mode: Mode) -> Settings {
    let mut settings = Settings::default();
    settings.algorithms.box_arbitrage = AlgorithmSettings { on, mode };
    settings
}

fn refused(
    settings: &Settings,
    change: Change,
    unix_seconds: i64,
    holidays: &Holidays,
) -> Option<String> {
    let moment = Moment {
        unix_seconds,
        holidays,
    };
    refusal(
        settings,
        Algorithm::BoxArbitrage,
        change,
        &moment,
        Holdings::default(),
    )
}

#[test]
fn the_on_switch_is_locked_from_08_45_to_15_45_on_a_trading_day() {
    let open = settings(true, Mode::Paper);
    let none = Holidays::none();
    for (hour, minute, second, locked) in [
        (8, 44, 59, false),
        (8, 45, 0, true),
        (12, 0, 0, true),
        (15, 44, 59, true),
        (15, 45, 0, false),
    ] {
        for change in [Change::On(false), Change::On(true)] {
            assert_eq!(
                refused(&open, change, at(MONDAY, hour, minute, second), &none),
                locked.then(|| LOCKED.to_owned()),
                "{hour:02}:{minute:02}:{second:02} {change:?}"
            );
        }
    }
}

#[test]
fn the_on_switch_is_free_all_day_on_a_weekend_and_a_special_holiday() {
    let open = settings(true, Mode::Paper);
    assert_eq!(
        refused(
            &open,
            Change::On(false),
            at(SATURDAY, 11, 0, 0),
            &Holidays::none()
        ),
        None
    );
    let holiday = Holidays::from_day_numbers([day_number_of(MONDAY).unwrap()]);
    assert_eq!(
        refused(&open, Change::On(false), at(MONDAY, 11, 0, 0), &holiday),
        None
    );
}

#[test]
fn a_weekend_with_a_special_session_is_locked_until_its_shifted_reset() {
    let special = Special::default()
        .add_session(
            SATURDAY,
            Session {
                opens_minute: 18 * 60 + 15,
                closes_minute: 19 * 60 + 15,
            },
        )
        .unwrap();
    let calendar = Holidays::none().with_special(&special);
    let open = settings(true, Mode::Paper);
    assert_eq!(
        refused(&open, Change::On(false), at(SATURDAY, 8, 44, 0), &calendar),
        None
    );
    assert_eq!(
        refused(&open, Change::On(false), at(SATURDAY, 16, 0, 0), &calendar),
        Some(LOCKED.to_owned()),
        "the session closes at 19:15, so the day's reset moves to 19:30"
    );
    assert_eq!(
        refused(&open, Change::On(false), at(SATURDAY, 19, 30, 0), &calendar),
        None
    );
}

#[test]
fn an_algorithm_holding_a_box_cannot_be_switched_off() {
    let open = settings(true, Mode::Paper);
    let moment = Moment {
        unix_seconds: at(SATURDAY, 11, 0, 0),
        holidays: &Holidays::none(),
    };
    let holding = |paper, live| {
        refusal(
            &open,
            Algorithm::BoxArbitrage,
            Change::On(false),
            &moment,
            Holdings { paper, live },
        )
    };
    assert_eq!(
        holding(1, 0).as_deref(),
        Some("holds 1 box, 0 live: close them first")
    );
    assert_eq!(
        holding(1, 1).as_deref(),
        Some("holds 2 boxes, 1 live: close them first")
    );
    assert_eq!(holding(0, 0), None);
    assert_eq!(
        refusal(
            &open,
            Algorithm::BoxArbitrage,
            Change::On(true),
            &moment,
            Holdings { paper: 3, live: 2 },
        ),
        None,
        "holding a box never stops it being switched on"
    );
}

#[test]
fn the_mode_moves_at_any_hour_but_only_while_the_algorithm_is_on() {
    let midday = at(MONDAY, 12, 0, 0);
    let none = Holidays::none();
    let open = settings(true, Mode::Paper);
    assert_eq!(
        refused(&open, Change::Mode(Mode::Live), midday, &none),
        None
    );
    assert_eq!(
        refused(
            &settings(true, Mode::Live),
            Change::Mode(Mode::Paper),
            midday,
            &none
        ),
        None,
        "paper is the safe direction and is never refused while on"
    );
    let off = settings(false, Mode::Paper);
    for mode in [Mode::Paper, Mode::Live] {
        assert_eq!(
            refused(&off, Change::Mode(mode), midday, &none).as_deref(),
            Some(SWITCHED_OFF)
        );
    }
}

#[test]
fn the_kill_switch_moves_no_algorithm_switch() {
    let mut killed = settings(true, Mode::Live);
    killed.set(Switch::Kill, true);
    let saturday = at(SATURDAY, 11, 0, 0);
    for change in [
        Change::On(false),
        Change::On(true),
        Change::Mode(Mode::Paper),
        Change::Mode(Mode::Live),
    ] {
        assert_eq!(
            refused(&killed, change, saturday, &Holidays::none()).as_deref(),
            Some(KILLED),
            "{change:?}"
        );
    }
}
