use super::*;

fn everything_available() -> Environment {
    Environment {
        browser_configured: true,
        telegram_configured: true,
        live_execution_built: true,
        market: MarketState::PreOpen,
    }
}

fn nothing_available() -> Environment {
    Environment {
        browser_configured: false,
        telegram_configured: false,
        live_execution_built: false,
        market: MarketState::ClosedWeekend,
    }
}

#[test]
fn every_switch_is_listed_once_with_a_distinct_key() {
    let mut keys: Vec<&str> = ORDER.iter().map(|switch| switch.key()).collect();
    let total = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), total);
    assert_eq!(total, 7);
}

#[test]
fn a_key_round_trips_and_an_unknown_key_is_refused() {
    for switch in ORDER {
        assert_eq!(Switch::from_key(switch.key()), Some(switch));
    }
    assert_eq!(Switch::from_key("live-trading"), None);
    assert_eq!(Switch::from_key(""), None);
    assert_eq!(Switch::from_key("rm -rf"), None);
}

#[test]
fn a_fresh_install_arms_nothing_but_still_runs_the_engine_it_always_ran() {
    let settings = Settings::default();
    for switch in [
        Switch::BrokerAutomatedLogin,
        Switch::TelegramControl,
        Switch::TelegramUpdates,
        Switch::LiveTrading,
        Switch::Kill,
    ] {
        assert!(
            !settings.value(switch),
            "{} must default off",
            switch.label()
        );
    }
    assert!(
        settings.value(Switch::EngineRun) && settings.value(Switch::EngineAutoStart),
        "a settings file written before these switches existed described an engine that ran, \
         so absent must not read as stopped for a whole session"
    );

    let written = serde_json::to_string(&settings).expect("settings encode");
    let read: Settings = serde_json::from_str("{}").expect("an empty object is settings");
    assert_eq!(
        serde_json::to_string(&read).expect("settings encode"),
        written,
        "the Default impl and the serde defaults have to agree"
    );
}

#[test]
fn inbound_telegram_is_never_available_because_it_is_not_built() {
    let (available, reason) = availability(Switch::TelegramControl, &everything_available());
    assert!(!available);
    assert!(reason.contains("not built"), "{reason}");
}

#[test]
fn live_trading_is_unavailable_until_an_execution_path_exists() {
    let mut environment = everything_available();
    environment.live_execution_built = false;
    let (available, reason) = availability(Switch::LiveTrading, &environment);
    assert!(!available);
    assert!(reason.contains("paper execution"), "{reason}");
}

#[test]
fn a_missing_sidecar_or_missing_telegram_makes_its_switch_unavailable() {
    let environment = nothing_available();
    let (login, login_reason) = availability(Switch::BrokerAutomatedLogin, &environment);
    assert!(!login);
    assert!(login_reason.contains("DHAN_BROWSER_URL"), "{login_reason}");

    let (updates, updates_reason) = availability(Switch::TelegramUpdates, &environment);
    assert!(!updates);
    assert!(
        updates_reason.contains("TELEGRAM_BOT_TOKEN"),
        "{updates_reason}"
    );
}

#[test]
fn the_kill_switch_is_always_available() {
    for environment in [everything_available(), nothing_available()] {
        let (available, reason) = availability(Switch::Kill, &environment);
        assert!(available, "the kill switch must never be unreachable");
        assert!(reason.is_empty());
    }
}

#[test]
fn live_trading_locks_only_while_it_is_on_and_the_market_is_open() {
    let mut settings = Settings::default();
    let mut environment = everything_available();

    environment.market = MarketState::Open;
    assert!(refusal(Switch::LiveTrading, &settings, &environment, true).is_none());

    settings.set(Switch::LiveTrading, true);
    assert!(
        refusal(Switch::LiveTrading, &settings, &environment, false).is_some(),
        "it cannot be turned off mid-session"
    );
    assert!(
        refusal(Switch::LiveTrading, &settings, &environment, true).is_none(),
        "setting it to the value it already holds is not a change to refuse"
    );

    environment.market = MarketState::PostClose;
    assert!(refusal(Switch::LiveTrading, &settings, &environment, false).is_none());

    environment.market = MarketState::Open;
    assert!(
        refusal(Switch::Kill, &settings, &environment, true).is_none(),
        "the kill switch must stay usable during a live session"
    );
}

#[test]
fn the_engine_switch_cannot_be_set_while_the_market_is_shut() {
    let settings = Settings::default();
    let mut environment = everything_available();

    environment.market = MarketState::Open;
    for wanted in [false, true] {
        assert!(
            refusal(Switch::EngineRun, &settings, &environment, wanted).is_none(),
            "it is settable in both directions while the market is open"
        );
    }

    for shut in [
        MarketState::PreOpen,
        MarketState::PostClose,
        MarketState::ClosedWeekend,
        MarketState::ClosedHoliday,
        MarketState::Reset,
    ] {
        environment.market = shut;
        for wanted in [false, true] {
            let reason = refusal(Switch::EngineRun, &settings, &environment, wanted)
                .unwrap_or_else(|| panic!("{shut:?} must refuse a set to {wanted}"));
            assert!(reason.contains("09:15-15:30 IST"), "{reason}");
        }
        assert!(
            refusal(Switch::EngineAutoStart, &settings, &environment, true).is_none(),
            "auto start is a policy for tomorrow, so it is settable any time"
        );
    }
}

#[test]
fn the_view_reports_a_reason_whenever_a_switch_cannot_be_touched() {
    let views = view(&Settings::default(), &nothing_available());
    assert_eq!(views.len(), 7);
    for entry in &views {
        if !entry.available {
            assert!(!entry.reason.is_empty(), "{} needs a reason", entry.key);
        }
        assert!(
            !entry.description.is_empty(),
            "{} needs help text",
            entry.key
        );
    }
}

#[test]
fn settings_round_trip_through_the_file_so_a_restart_keeps_the_kill_switch() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("nested").join("settings.json");

    let mut settings = Settings::default();
    settings.set(Switch::Kill, true);
    settings.set(Switch::TelegramUpdates, true);
    save(&path, &settings).unwrap();

    let loaded = load(&path);
    assert!(loaded.value(Switch::Kill));
    assert!(loaded.value(Switch::TelegramUpdates));
    assert!(!loaded.value(Switch::LiveTrading));
}

#[test]
fn a_missing_or_corrupt_settings_file_falls_back_to_everything_off() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("absent.json");
    assert!(!load(&missing).value(Switch::Kill));

    let corrupt = directory.path().join("corrupt.json");
    std::fs::write(&corrupt, b"{not json").unwrap();
    let loaded = load(&corrupt);
    for switch in ORDER {
        assert_eq!(
            loaded.value(switch),
            matches!(switch, Switch::EngineRun | Switch::EngineAutoStart),
            "{} did not fall back to its default",
            switch.label()
        );
    }
}

#[test]
fn an_unknown_field_in_the_file_does_not_discard_the_known_ones() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    std::fs::write(
        &path,
        br#"{"kill_switch": true, "a_switch_from_the_future": true}"#,
    )
    .unwrap();
    assert!(load(&path).value(Switch::Kill));
}

#[test]
fn authority_is_projected_from_the_settings_rather_than_stored_beside_them() {
    let mut settings = Settings::default();
    settings.set(Switch::EngineRun, false);
    assert_eq!(
        Authority::of(&settings, MarketState::Open, midday()),
        Authority::default()
    );

    settings.set(Switch::EngineRun, true);
    assert_eq!(
        Authority::of(&settings, MarketState::Open, midday()),
        Authority {
            killed: false,
            running: true,
            entries_open: true,
            live_permitted: false,
        }
    );

    settings.set(Switch::Kill, true);
    settings.set(Switch::LiveTrading, true);
    assert_eq!(
        Authority::of(&settings, MarketState::Open, midday()),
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
        Authority::of(&settings, MarketState::Open, midday()),
        Authority {
            killed: false,
            running: true,
            entries_open: true,
            live_permitted: true,
        },
        "a switch that does not bear on execution must not change what execution is allowed"
    );

    let distinct = [
        Authority::KILLED,
        Authority::LIVE_OFF,
        Authority::STOPPED,
        Authority::DRAINING,
    ];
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
    Authority::of(&settings, market, at_ist(second_of_day))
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
