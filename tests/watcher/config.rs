use super::*;

use crate::control::fixtures::sane;
use crate::control::profiles::{Band, ExitFloor};
use crate::strategy::money::Money;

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
        crate::strategy::fees::DHAN_NSE_OPTIONS.version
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
        crate::strategy::box_math::FloorBasis::Net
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
