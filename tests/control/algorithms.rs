use super::*;
use crate::control::authority::Authority;
use crate::control::switches::{Settings, Switch, load, save};
use crate::market::session::MarketState;

const FILE_BEFORE_ALGORITHMS: &str = r#"{
  "engine_run": true,
  "engine_auto_start": true,
  "broker_automated_login": true,
  "telegram_updates": true,
  "live_trading": true,
  "kill_switch": false,
  "engine_run_day": 20733,
  "console_master": true,
  "deactivated": 0
}"#;

fn midday() -> i64 {
    let day = crate::market::clock::ist_day_number(crate::market::clock::now_seconds());
    day * crate::market::clock::SECONDS_PER_DAY + 11 * 3600
        - crate::market::clock::IST_OFFSET_SECONDS
}

fn live_permitted(settings: &Settings) -> bool {
    Authority::of(
        settings,
        Algorithm::BoxArbitrage,
        MarketState::Open,
        midday(),
    )
    .live_permitted
}

fn chosen(on: bool, mode: Mode) -> Settings {
    let mut settings = Settings::default();
    settings.algorithms.box_arbitrage = AlgorithmSettings { on, mode };
    settings
}

#[test]
fn a_file_from_before_the_algorithms_runs_box_arbitrage_on_paper_whatever_live_trading_held() {
    let read: Settings = serde_json::from_str(FILE_BEFORE_ALGORITHMS).expect("today's file");
    assert!(read.live_trading, "the permit itself is kept");
    assert_eq!(
        read.algorithms.of(Algorithm::BoxArbitrage),
        AlgorithmSettings {
            on: true,
            mode: Mode::Paper
        },
        "box arbitrage runs today, so it starts on; its mode starts at paper (SAF-1)"
    );
    assert!(
        !live_permitted(&read),
        "the first start after the build must not place a real order until live is chosen"
    );
}

#[test]
fn a_fresh_install_runs_box_arbitrage_on_paper() {
    let fresh = Settings::default();
    assert_eq!(fresh.algorithms.box_arbitrage.mode, Mode::Paper);
    assert!(fresh.algorithms.box_arbitrage.on);
    let empty: Settings = serde_json::from_str(r#"{"algorithms": {}}"#).expect("no entry");
    assert_eq!(empty.algorithms, Algorithms::default());
    let no_mode: Settings =
        serde_json::from_str(r#"{"algorithms": {"box_arbitrage": {"on": false}}}"#)
            .expect("an entry without a mode");
    assert_eq!(no_mode.algorithms.box_arbitrage.mode, Mode::Paper);
    assert!(!no_mode.algorithms.box_arbitrage.on);
}

#[test]
fn the_choice_survives_a_restart() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("settings.json");
    let mut written = chosen(true, Mode::Live);
    written.set(Switch::LiveTrading, true);
    save(&path, &written).expect("settings write");
    let read = load(&path);
    assert_eq!(read, written);
    assert!(live_permitted(&read));
}

#[test]
fn an_algorithm_is_live_only_with_live_trading_on_and_its_own_mode_live() {
    let mut live = chosen(true, Mode::Live);
    live.set(Switch::LiveTrading, true);
    assert!(live_permitted(&live));

    let mut without_permit = live;
    without_permit.set(Switch::LiveTrading, false);
    assert!(
        !live_permitted(&without_permit),
        "Live Trading is the permit"
    );

    let mut paper = live;
    paper.algorithms.box_arbitrage.mode = Mode::Paper;
    assert!(
        !live_permitted(&paper),
        "the algorithm's own mode is the choice"
    );

    let mut off = live;
    off.algorithms.box_arbitrage.on = false;
    assert!(
        !live_permitted(&off),
        "an algorithm that is off places nothing"
    );
}

#[test]
fn an_algorithm_that_is_off_is_not_running_and_opens_nothing() {
    let off = chosen(false, Mode::Paper);
    let authority = Authority::of(&off, Algorithm::BoxArbitrage, MarketState::Open, midday());
    assert!(!authority.running);
    assert!(!authority.entries_open);
    assert!(!off.algorithms.any_on());
    assert!(chosen(true, Mode::Paper).algorithms.any_on());
}

#[test]
fn the_kill_switch_still_halts_a_live_algorithm() {
    let mut killed = chosen(true, Mode::Live);
    killed.set(Switch::LiveTrading, true);
    killed.set(Switch::Kill, true);
    let authority = Authority::of(
        &killed,
        Algorithm::BoxArbitrage,
        MarketState::Open,
        midday(),
    );
    assert!(authority.killed);
    assert!(!authority.running);
    assert!(!authority.entries_open);
}
