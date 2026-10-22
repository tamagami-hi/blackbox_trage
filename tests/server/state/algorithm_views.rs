use super::*;
use crate::control::algorithms::AlgorithmSettings;
use crate::market::clock::{IST_OFFSET_SECONDS, SECONDS_PER_DAY, day_number_of};
use crate::server::state::EngineState;

fn at(date: &str, hour: i64) -> i64 {
    day_number_of(date).unwrap() * SECONDS_PER_DAY - IST_OFFSET_SECONDS + hour * 3600
}

fn snapshot_with(on: bool, mode: Mode, live_trading: bool, killed: bool) -> Snapshot {
    let mut snapshot = EngineState::new().snapshot();
    snapshot.settings.algorithms.box_arbitrage = AlgorithmSettings { on, mode };
    snapshot.settings.live_trading = live_trading;
    snapshot.settings.kill_switch = killed;
    snapshot
}

fn only(snapshot: &Snapshot, unix_seconds: i64) -> AlgorithmView {
    views(snapshot, unix_seconds, &Holidays::none())
        .into_iter()
        .next()
        .expect("box arbitrage has a card")
}

#[test]
fn the_effective_mode_is_live_only_with_the_permit_and_the_choice() {
    for (on, mode, live_trading, expected) in [
        (false, Mode::Paper, false, Effective::Off),
        (false, Mode::Paper, true, Effective::Off),
        (true, Mode::Paper, false, Effective::Paper),
        (true, Mode::Paper, true, Effective::Paper),
        (true, Mode::Live, false, Effective::Armed),
        (true, Mode::Live, true, Effective::Live),
    ] {
        let snapshot = snapshot_with(on, mode, live_trading, false);
        assert_eq!(
            effective_of(&snapshot, Algorithm::BoxArbitrage),
            expected,
            "on {on}, {mode:?}, live trading {live_trading}"
        );
    }
}

#[test]
fn the_state_word_is_derived_from_the_engine() {
    let saturday = at("2026-10-03", 11);
    let mut running = snapshot_with(true, Mode::Live, false, false);
    running.watcher.run_state = "running";
    assert_eq!(
        only(&running, saturday).state,
        "armed · paper (Live Trading is off)"
    );
    running.settings.live_trading = true;
    assert_eq!(only(&running, saturday).state, "running · live");

    let mut killed = snapshot_with(true, Mode::Paper, false, true);
    killed.watcher.run_state = "stopped";
    assert_eq!(only(&killed, saturday).state, "halted");

    let mut draining = snapshot_with(true, Mode::Live, true, true);
    draining.watcher.run_state = "draining";
    draining.execution.live.open = 2;
    assert_eq!(only(&draining, saturday).state, "closing · 2 open");

    assert_eq!(
        only(&snapshot_with(false, Mode::Paper, true, false), saturday).state,
        "off"
    );
}

#[test]
fn holdings_and_marks_stay_apart_per_mode() {
    let mut snapshot = snapshot_with(true, Mode::Live, true, false);
    snapshot.execution.paper.open = 2;
    snapshot.execution.live.open = 1;
    snapshot.watcher.marks.unrealised.paper = Some("1240.00".to_owned());
    snapshot.watcher.marks.unrealised.live = Some("-310.50".to_owned());

    let view = only(&snapshot, at("2026-10-03", 11));

    assert_eq!(view.holds, HoldsView { paper: 2, live: 1 });
    assert_eq!(
        view.pnl,
        PnlView {
            paper: Some("1240.00".to_owned()),
            live: Some("-310.50".to_owned()),
        },
        "paper and live are never added (REC-4)"
    );
    assert_eq!(
        view.on_refusal.as_deref(),
        Some("holds 3 boxes, 1 live: close them first")
    );
}

#[test]
fn an_algorithm_that_is_off_has_no_pages_and_cannot_choose_a_mode() {
    let off = only(
        &snapshot_with(false, Mode::Paper, false, false),
        at("2026-10-03", 11),
    );
    assert!(off.pages.is_empty());
    assert_eq!(
        off.mode_refusal.as_deref(),
        Some(algorithm_refusals::SWITCHED_OFF)
    );
    assert_eq!(off.on_refusal, None, "free on a Saturday");

    let on = only(
        &snapshot_with(true, Mode::Paper, false, false),
        at("2026-10-05", 11),
    );
    assert_eq!(on.pages, PAGES.to_vec());
    assert_eq!(on.on_refusal.as_deref(), Some(algorithm_refusals::LOCKED));
    assert_eq!(on.mode_refusal, None, "the mode moves at any hour");
}

#[test]
fn the_wire_names_the_mode_and_the_effective_mode_in_lowercase() {
    let view = only(
        &snapshot_with(true, Mode::Live, false, false),
        at("2026-10-03", 11),
    );
    let wire = serde_json::to_value(&view).expect("the view encodes");
    assert_eq!(wire["key"], "box_arbitrage");
    assert_eq!(wire["mode"], "live");
    assert_eq!(wire["effective"], "armed");
}
