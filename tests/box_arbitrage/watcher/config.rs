use super::*;

use crate::common::money::Money;
use crate::control::fixtures::sane;
use crate::control::profiles::{Band, ExitFloor};

#[test]
fn a_profile_becomes_the_watcher_configuration_without_any_default_of_its_own() {
    let profile = sane();
    let config = WatcherConfig::from_profile(&profile);

    assert_eq!(config.band, ScanBand::Two);
    assert_eq!(config.heartbeat.as_millis(), 50);
    assert_eq!(config.lot_multiplier, 1);
    assert_eq!(config.budgets.entry_gate, Money::from_paise(120_000));
    assert_eq!(config.budgets.safety_buffer, Money::from_paise(15_000));
    assert_eq!(
        config.card.version,
        crate::common::fees::DHAN_NSE_OPTIONS.version
    );
}

#[test]
fn the_band_maps_one_for_one_and_nothing_else_is_reachable() {
    for (band, expected) in [
        (Band::One, ScanBand::One),
        (Band::Two, ScanBand::Two),
        (Band::Three, ScanBand::Three),
    ] {
        let mut profile = sane();
        profile.selector.band = band;
        assert_eq!(WatcherConfig::from_profile(&profile).band, expected);
    }
}

#[test]
fn a_percentage_becomes_a_rational_rate_and_never_a_float() {
    let config = WatcherConfig::from_profile(&sane());

    assert_eq!(config.exit.convergence_fraction.numerator(), 20);
    assert_eq!(config.exit.convergence_fraction.denominator(), 100);
    assert_eq!(config.exit.profit_capture_fraction.numerator(), 75);
}

#[test]
fn the_exit_floor_choice_survives_the_conversion() {
    let mut profile = sane();
    profile.exits.floor = ExitFloor::Net;
    let config = WatcherConfig::from_profile(&profile);
    assert_eq!(
        config.exit.floor_basis,
        crate::box_arbitrage::strategy::box_math::FloorBasis::Net
    );
}

#[test]
fn the_exit_allowance_is_the_same_number_on_both_sides_of_the_trade() {
    let config = WatcherConfig::from_profile(&sane());
    assert_eq!(
        config.exit.exit_slippage, config.budgets.exit_slippage,
        "one exit allowance, read by both the entry estimate and the exit floor"
    );
}

#[test]
fn the_authorising_arm_follows_the_quantity_awareness_switch() {
    let mut profile = sane();
    profile.watcher.quantity_aware = true;
    assert_eq!(
        WatcherConfig::from_profile(&profile).authorising_arm(),
        Arm::DepthAware
    );

    profile.watcher.quantity_aware = false;
    assert_eq!(
        WatcherConfig::from_profile(&profile).authorising_arm(),
        Arm::TouchOnly
    );
}

#[test]
fn both_directions_enabled_yields_two_directions_to_price() {
    let mut profile = sane();
    assert_eq!(WatcherConfig::from_profile(&profile).directions().len(), 2);

    profile.watcher.short_boxes = false;
    assert_eq!(WatcherConfig::from_profile(&profile).directions().len(), 1);
}

#[test]
fn the_expiry_window_opens_its_minutes_before_the_close_on_expiry_day() {
    let expiry = 20_700;
    let close = crate::market::session::CLOSE_MINUTE;
    let at = |day: i64, minute: i64| SessionClock { day, minute };

    assert!(!at(expiry - 1, close - 1).inside_expiry_window(expiry, 30));
    assert!(!at(expiry, close - 31).inside_expiry_window(expiry, 30));
    assert!(at(expiry, close - 30).inside_expiry_window(expiry, 30));
    assert!(
        at(expiry + 1, 0).inside_expiry_window(expiry, 30),
        "a box still held after its expiry is inside the window, not outside it"
    );
    assert!(
        !at(expiry, close - 1).inside_expiry_window(expiry, 0),
        "zero minutes means the window opens only at the close"
    );
}

#[test]
fn the_session_clock_reads_the_ist_day_and_minute() {
    let ist_midnight = 20_700 * 86_400 - 19_800;
    let clock = SessionClock::at(ist_midnight + 15 * 3_600 + 20 * 60 + 59);
    assert_eq!(clock.day, 20_700);
    assert_eq!(clock.minute, 15 * 60 + 20);
}

#[test]
fn the_pre_quote_point_is_its_share_of_the_minimum_hold_and_absent_when_unset() {
    let mut profile = sane();
    profile.exits.minimum_hold_ms = 2_000;
    assert_eq!(WatcherConfig::from_profile(&profile).prequote_ms, None);

    profile.exits.prequote_percent = Some(70);
    assert_eq!(
        WatcherConfig::from_profile(&profile).prequote_ms,
        Some(1_400)
    );
}
