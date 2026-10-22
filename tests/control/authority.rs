use super::*;
use crate::box_arbitrage::execution::records::Mode;
use crate::control::algorithms::Algorithm;
use crate::control::switches::{Settings, Switch};
use crate::market::session::MarketState;

#[test]
fn authority_is_projected_from_the_settings_rather_than_stored_beside_them() {
    let mut settings = Settings::default();
    settings.set(Switch::EngineRun, false);
    assert_eq!(
        Authority::of(
            &settings,
            Algorithm::BoxArbitrage,
            MarketState::Open,
            midday()
        ),
        Authority::default()
    );

    settings.set(Switch::EngineRun, true);
    assert_eq!(
        Authority::of(
            &settings,
            Algorithm::BoxArbitrage,
            MarketState::Open,
            midday()
        ),
        Authority {
            killed: false,
            running: true,
            entries_open: true,
            live_permitted: false,
        }
    );

    settings.set(Switch::Kill, true);
    settings.set(Switch::LiveTrading, true);
    settings.algorithms.box_arbitrage.mode = Mode::Live;
    assert_eq!(
        Authority::of(
            &settings,
            Algorithm::BoxArbitrage,
            MarketState::Open,
            midday()
        ),
        Authority {
            killed: true,
            running: false,
            entries_open: false,
            live_permitted: true,
        },
        "the kill switch outranks the engine switch in the projection itself"
    );

    settings.set(Switch::Kill, false);
    settings.set(Switch::TelegramUpdates, true);
    settings.set(Switch::BrokerAutomatedLogin, true);
    assert_eq!(
        Authority::of(
            &settings,
            Algorithm::BoxArbitrage,
            MarketState::Open,
            midday()
        ),
        Authority {
            killed: false,
            running: true,
            entries_open: true,
            live_permitted: true,
        },
        "a switch that does not bear on execution must not change what execution is allowed"
    );

    let distinct = [Authority::KILLED, Authority::STOPPED, Authority::DRAINING];
    let mut seen: Vec<&str> = distinct.to_vec();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(
        seen.len(),
        distinct.len(),
        "two refusals that read the same teach an operator nothing"
    );
}

fn midday() -> i64 {
    at_ist(11 * 3600)
}

fn at_ist(second_of_day: i64) -> i64 {
    let day = crate::market::clock::ist_day_number(crate::market::clock::now_seconds());
    day * crate::market::clock::SECONDS_PER_DAY + second_of_day
        - crate::market::clock::IST_OFFSET_SECONDS
}

fn authority(engine_run: bool, killed: bool, second_of_day: i64) -> Authority {
    let mut settings = Settings::default();
    settings.set(Switch::EngineRun, engine_run);
    settings.set(Switch::Kill, killed);
    let market = if (9 * 3600 + 15 * 60..15 * 3600 + 30 * 60).contains(&second_of_day) {
        MarketState::Open
    } else {
        MarketState::PostClose
    };
    Authority::of(
        &settings,
        Algorithm::BoxArbitrage,
        market,
        at_ist(second_of_day),
    )
}

#[test]
fn stopping_the_engine_drains_the_book_before_it_halts() {
    const FLAT: (bool, bool) = (false, false);
    const PAPER: (bool, bool) = (true, false);
    const LIVE: (bool, bool) = (true, true);

    let running = authority(true, false, 11 * 3600);
    for (exposed, live) in [FLAT, PAPER, LIVE] {
        assert_eq!(
            running.state(exposed, live),
            RunState::Running,
            "an open book does not stop a running engine from opening more"
        );
    }

    let stopped_by_hand = authority(false, false, 11 * 3600);
    assert_eq!(
        stopped_by_hand.state(FLAT.0, FLAT.1),
        RunState::Stopped,
        "there is nothing to drain, so off means off"
    );
    assert_eq!(
        stopped_by_hand.state(PAPER.0, PAPER.1),
        RunState::Draining(Drain::Halting),
        "stopping with a box open closes it first; that is the whole difference from a kill"
    );

    let after_entries_closed = authority(true, false, 15 * 3600 + 25 * 60);
    assert_eq!(
        after_entries_closed.state(FLAT.0, FLAT.1),
        RunState::Stopped
    );
    assert_eq!(
        after_entries_closed.state(PAPER.0, PAPER.1),
        RunState::Draining(Drain::EntriesClosed),
        "15:20 to 15:30 is the budget for getting flat, not a stop"
    );

    let killed = authority(true, true, 11 * 3600);
    assert_eq!(
        killed.state(FLAT.0, FLAT.1),
        RunState::Stopped,
        "a kill with nothing open is the immediate halt it always was"
    );
    assert_eq!(
        killed.state(PAPER.0, PAPER.1),
        RunState::Stopped,
        "paper positions are fiction and carry no delivery obligation, so they do not drain"
    );
    assert_eq!(
        killed.state(LIVE.0, LIVE.1),
        RunState::Draining(Drain::Killed),
        "a kill that strands a real position freezes risk instead of stopping it"
    );

    for state in [
        RunState::Running,
        RunState::Draining(Drain::Killed),
        RunState::Draining(Drain::EntriesClosed),
        RunState::Draining(Drain::Halting),
        RunState::Stopped,
    ] {
        assert_eq!(
            state.admits_entries(),
            state == RunState::Running,
            "{state:?} must only admit entries while running"
        );
        assert_eq!(
            state.admits_exits(),
            state != RunState::Stopped,
            "{state:?} must keep closing unless it is stopped"
        );
        assert_eq!(
            state.closes_unconditionally(),
            matches!(state, RunState::Draining(_)),
            "{state:?} must ignore the economic conditions only while draining"
        );
        assert_eq!(state.detail().is_none(), state == RunState::Running);
    }
}

#[test]
fn a_run_carried_from_an_earlier_session_does_not_project_as_running() {
    let today = crate::market::clock::ist_day_number(midday());
    let carried = Settings::default().switched(Switch::EngineRun, true, today - 1);
    assert!(
        !Authority::of(
            &carried,
            Algorithm::BoxArbitrage,
            MarketState::Open,
            midday()
        )
        .running,
        "an engine switched on yesterday and never stopped must not trade today"
    );

    let current = Settings::default().switched(Switch::EngineRun, true, today);
    assert!(
        Authority::of(
            &current,
            Algorithm::BoxArbitrage,
            MarketState::Open,
            midday()
        )
        .running
    );
}

#[test]
fn without_auto_start_the_clock_closes_no_entries_before_the_market_does() {
    let mut settings = Settings::default();
    settings.set(Switch::EngineRun, true);
    settings.set(Switch::EngineAutoStart, false);
    let late = at_ist(15 * 3600 + 25 * 60);

    let manual = Authority::of(&settings, Algorithm::BoxArbitrage, MarketState::Open, late);
    assert!(
        manual.entries_open,
        "15:20 belongs to auto start; with it off only the operator or the close stops entries"
    );
    assert_eq!(manual.state(true, false), RunState::Running);

    settings.set(Switch::EngineAutoStart, true);
    assert!(
        !Authority::of(&settings, Algorithm::BoxArbitrage, MarketState::Open, late).entries_open,
        "with auto start on, entries still close at 15:20"
    );

    settings.set(Switch::EngineAutoStart, false);
    let closed = Authority::of(
        &settings,
        Algorithm::BoxArbitrage,
        MarketState::PostClose,
        at_ist(16 * 3600),
    );
    assert!(
        !closed.running,
        "the switch stays on after the close, but nothing trades with no market"
    );
}
