use super::*;
use crate::box_arbitrage::execution::records::Mode;
use crate::market::calendar::Holidays;
use crate::market::clock::{IST_OFFSET_SECONDS, SECONDS_PER_DAY, day_number_of};

fn saturday() -> i64 {
    day_number_of("2026-10-03").unwrap() * SECONDS_PER_DAY - IST_OFFSET_SECONDS + 11 * 3600
}

fn decided(settings: &Settings, change: Change) -> Result<Option<Settings>, String> {
    let holidays = Holidays::none();
    let moment = Moment {
        unix_seconds: saturday(),
        holidays: &holidays,
    };
    decide(
        settings,
        Algorithm::BoxArbitrage,
        change,
        &moment,
        Holdings::default(),
    )
}

#[test]
fn switching_an_algorithm_off_also_returns_its_mode_to_paper() {
    let mut live = Settings::default();
    live.algorithms.box_arbitrage.mode = Mode::Live;

    let off = decided(&live, Change::On(false))
        .expect("free on a Saturday")
        .expect("a change");
    assert_eq!(
        off.algorithms.box_arbitrage,
        AlgorithmSettings {
            on: false,
            mode: Mode::Paper
        }
    );

    let on_again = decided(&off, Change::On(true))
        .expect("free on a Saturday")
        .expect("a change");
    assert_eq!(
        on_again.algorithms.box_arbitrage.mode,
        Mode::Paper,
        "turning an algorithm on starts it on paper (SAF-1)"
    );
}

#[test]
fn a_choice_already_in_force_changes_nothing_and_is_never_refused() {
    let killed = Settings {
        kill_switch: true,
        ..Settings::default()
    };
    assert_eq!(decided(&killed, Change::On(true)), Ok(None));
    assert_eq!(decided(&killed, Change::Mode(Mode::Paper)), Ok(None));
    assert!(decided(&killed, Change::Mode(Mode::Live)).is_err());
}

#[test]
fn a_mode_change_touches_no_other_setting() {
    let before = Settings {
        live_trading: true,
        engine_run: false,
        ..Settings::default()
    };
    let after = decided(&before, Change::Mode(Mode::Live))
        .expect("allowed")
        .expect("a change");
    assert_eq!(
        Settings {
            algorithms: before.algorithms,
            ..after
        },
        before
    );
    assert_eq!(after.algorithms.box_arbitrage.mode, Mode::Live);
}

#[test]
fn every_report_of_an_algorithm_says_whether_it_trades_live() {
    let line = |on, mode, live_trading| {
        let mut settings = Settings {
            live_trading,
            ..Settings::default()
        };
        settings.algorithms.box_arbitrage = AlgorithmSettings { on, mode };
        crate::server::state::algorithm_line(&settings, Algorithm::BoxArbitrage)
    };
    assert_eq!(line(false, Mode::Paper, true), "off");
    assert_eq!(
        line(true, Mode::Paper, true),
        "on, mode paper, trading paper"
    );
    assert_eq!(
        line(true, Mode::Live, false),
        "on, mode live, trading paper",
        "a live choice without the permit must not read as live"
    );
    assert_eq!(line(true, Mode::Live, true), "on, mode live, trading live");
}
