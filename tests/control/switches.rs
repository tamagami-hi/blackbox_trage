use super::*;

fn everything_available() -> Environment {
    Environment {
        browser_configured: true,
        telegram_configured: true,
        live_execution_built: true,
    }
}

fn nothing_available() -> Environment {
    Environment {
        browser_configured: false,
        telegram_configured: false,
        live_execution_built: false,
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
fn every_available_switch_is_settable_either_way_at_any_hour() {
    let environment = everything_available();
    for switch in ORDER {
        if !availability(switch, &environment).0 {
            continue;
        }
        for wanted in [false, true] {
            assert!(
                refusal(switch, &environment, wanted).is_none(),
                "{} must be settable to {wanted} whatever the clock says",
                switch.label()
            );
        }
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
fn a_run_switched_on_in_an_earlier_session_is_carried_no_further() {
    let today = 20_720;
    let on = Settings::default().switched(Switch::EngineRun, true, today - 1);
    assert_eq!(on.engine_run_day, Some(today - 1));
    assert!(
        !on.run_carried(today - 1),
        "the session it was switched on in"
    );
    assert!(
        on.run_carried(today),
        "the process was down across the close"
    );

    let off = on.switched(Switch::EngineRun, false, today);
    assert_eq!(off.engine_run_day, None);
    assert!(!off.run_carried(today));

    let untouched = on.switched(Switch::TelegramUpdates, true, today);
    assert_eq!(
        untouched.engine_run_day,
        Some(today - 1),
        "another switch must not re-date the run"
    );

    let manual = on.switched(Switch::EngineAutoStart, false, today - 1);
    assert!(
        !manual.run_carried(today),
        "without auto start nothing but the operator moves the engine switch"
    );

    let written: Settings =
        serde_json::from_str(r#"{"engine_run": true}"#).expect("a file from before the stamp");
    assert!(
        !written.run_carried(today),
        "a file written before the day was recorded keeps the engine it always ran"
    );
}

#[test]
fn an_unavailable_switch_left_on_can_still_be_turned_off() {
    let mut settings = Settings::default();
    settings.set(Switch::LiveTrading, true);
    settings.set(Switch::BrokerAutomatedLogin, true);
    let environment = nothing_available();

    for switch in [Switch::LiveTrading, Switch::BrokerAutomatedLogin] {
        assert!(
            refusal(switch, &environment, false).is_none(),
            "{} would be stuck on with nothing able to act on it",
            switch.label()
        );
        assert!(refusal(switch, &environment, true).is_some());
    }

    let live = view(&settings, &environment)
        .into_iter()
        .find(|entry| entry.key == Switch::LiveTrading.key())
        .expect("live trading is listed");
    assert!(!live.available && live.value);
    assert!(live.reason.contains("paper execution"), "{}", live.reason);
}
