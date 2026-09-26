use super::*;

use crate::box_arbitrage::strategy::box_math::{Direction, OpenBox};
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::support::{LOT, box_ladder, config, snapshot_with};
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, Quantity};

fn held(
    snapshot: &crate::market_data::snapshot::EvaluationSnapshot,
    entry_charges: i64,
) -> MonitoredBox {
    let slots = &snapshot.underlyings[0].strikes;
    let lower = slots[0];
    let upper = slots[2];
    let quantity = Quantity::from_lots(LOT, 1).expect("positive");
    MonitoredBox {
        intent: Arc::from("2026-09-23-000001"),
        security_ids: [1, 2, 3, 4],
        position: OpenBox {
            direction: Direction::Long,
            width_units: upper.strike_units - lower.strike_units,
            quantity,
            filled_debit: Money::from_rupees(0),
            gross_edge_at_entry: Money::from_rupees(2_000),
            expected_net_at_entry: Money::from_rupees(1_200),
            entry_charges_incurred: Money::from_rupees(entry_charges),
        },
        legs: [lower.call, upper.call, upper.put, lower.put],
        expiring: false,
        expires_today: false,
        stock_option: false,
    }
}

#[test]
fn an_empty_position_view_monitors_nothing_and_signals_nothing() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);

    let outcome = monitor(
        &snapshot,
        &[],
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert_eq!(outcome.counts, MonitorCounts::default());
    assert!(outcome.signals.is_empty());
}

#[test]
fn an_open_box_is_priced_against_the_reverse_side_of_the_current_book() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 300)];

    let outcome = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert_eq!(outcome.counts.monitored, 1);
    assert_eq!(outcome.counts.unpriced, 0);
}

#[test]
fn a_leg_whose_book_left_the_generation_is_unpriced_and_never_read_as_flat() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 300)];
    snapshot.contracts[positions[0].legs[1]].book_live = false;

    let outcome = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert_eq!(outcome.counts.monitored, 1);
    assert_eq!(outcome.counts.unpriced, 1);
    assert!(
        outcome.signals.is_empty(),
        "an unpriceable leg must not produce an exit, and must not imply the box is gone"
    );
}

#[test]
fn a_drain_signals_an_exit_a_quiet_book_does_not() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 100_000)];

    let quiet = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );
    assert!(quiet.signals.is_empty());
    assert_eq!(quiet.counts.drained, 0);

    let drained = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Everything,
    );
    assert_eq!(drained.counts.drained, 1);
    assert_eq!(drained.signals.len(), 1);
    assert_eq!(drained.signals[0].reason.label(), "DRAIN");
    assert_eq!(&*drained.signals[0].intent, "2026-09-23-000001");
    assert!(
        drained.signals[0].net_pnl < Money::ZERO,
        "the fixture closes at a loss, which is the point: a drain is not asking"
    );
}

#[test]
fn a_box_inside_its_expiry_window_closes_even_at_a_loss() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let expiring = MonitoredBox {
        expiring: true,
        stock_option: false,
        ..held(&snapshot, 100_000)
    };

    let outcome = monitor(
        &snapshot,
        &[expiring],
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert_eq!(outcome.counts.expiry, 1);
    assert_eq!(outcome.signals.len(), 1);
    assert_eq!(outcome.signals[0].reason.label(), "EXPIRY_SAFETY");
    assert!(
        outcome.signals[0].net_pnl < Money::ZERO,
        "the same quiet box that holds outside the window is closed inside it"
    );
}

#[test]
fn a_reason_that_fired_on_its_merits_outranks_the_expiry_window() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let profitable = held(&snapshot, 0);
    let on_merits = monitor(
        &snapshot,
        std::slice::from_ref(&profitable),
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );
    assert_eq!(
        on_merits.signals.len(),
        1,
        "the fixture closes on its merits"
    );
    let merit = on_merits.signals[0].reason;

    let expiring = monitor(
        &snapshot,
        &[MonitoredBox {
            expiring: true,
            stock_option: false,
            ..profitable
        }],
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );
    assert_eq!(expiring.signals[0].reason, merit);
    assert_eq!(expiring.counts.expiry, 0);
}

#[test]
fn a_per_unit_exit_floor_scaled_by_the_position_holds_a_box_the_flat_floor_releases() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let mut settings = config(ScanBand::Two, true, 1_200);
    let profitable = held(&snapshot, 0);
    let on_flat = monitor(
        &snapshot,
        std::slice::from_ref(&profitable),
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );
    assert_eq!(on_flat.signals.len(), 1, "the flat floor lets it close");

    settings.per_unit.minimum_exit_net = Money::from_rupees(1_000);
    let on_scaled = monitor(
        &snapshot,
        &[profitable],
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert!(on_scaled.signals.is_empty());
    assert_eq!(on_scaled.counts.unpriced, 0);
}

#[test]
fn a_session_end_carry_closes_only_the_box_that_expires_today() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let quiet = held(&snapshot, 100_000);
    let expiring_today = MonitoredBox {
        intent: Arc::from("2026-09-23-000002"),
        expires_today: true,
        ..quiet.clone()
    };

    let outcome = monitor(
        &snapshot,
        &[quiet, expiring_today],
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::ExpiringToday,
    );

    assert_eq!(outcome.counts.drained, 1);
    assert_eq!(outcome.counts.carried, 1);
    assert_eq!(outcome.signals.len(), 1);
    assert_eq!(outcome.signals[0].intent.as_ref(), "2026-09-23-000002");
    assert_eq!(outcome.signals[0].reason.label(), "DRAIN");
}
