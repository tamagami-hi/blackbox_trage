use super::*;

use crate::box_arbitrage::strategy::box_math::{Direction, OpenBox};
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::support::{LOT, box_ladder, config, snapshot_with};
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, Quantity};

fn monitor(
    snapshot: &EvaluationSnapshot,
    positions: &[MonitoredBox],
    policy: &ExitPolicy,
    per_unit: &PerUnit,
    card: &RateCard,
    scope: DrainScope,
) -> MonitorOutcome {
    monitor_quoted(snapshot, positions, (policy, per_unit, card), scope, None)
}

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
        mode: crate::box_arbitrage::execution::records::Mode::Paper,
        opened_at_ms: 1_790_000_000_000,
        requested: false,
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

#[test]
fn a_box_that_signals_no_exit_is_still_marked_to_the_market() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 100_000)];

    let outcome = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert!(
        outcome.signals.is_empty(),
        "a box deep in the red on its charges signals nothing"
    );
    assert_eq!(
        outcome.marks.len(),
        1,
        "every open box is marked every pass, whether or not it wants to exit"
    );
    let Mark::Priced(priced) = outcome.marks[0].mark else {
        panic!("a live book prices the mark");
    };
    assert!(
        priced.net_pnl < Money::ZERO,
        "the unrealised figure is the loss it is carrying: {:?}",
        priced.net_pnl
    );
    assert_eq!(outcome.marks[0].mode, Mode::Paper);
    assert_eq!(outcome.marks[0].opened_at_ms, 1_790_000_000_000);
    assert!(
        priced.profit_target > priced.floor_net,
        "the gap to the target is still open"
    );
}

#[test]
fn a_leg_with_no_live_book_is_marked_unpriced_rather_than_zero() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 300)];
    snapshot.contracts[positions[0].legs[2]].book_live = false;

    let outcome = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert_eq!(outcome.marks.len(), 1);
    match outcome.marks[0].mark {
        Mark::Unpriced(reason) => assert_eq!(reason, "a leg's book is not live on this pass"),
        Mark::Priced(_) => panic!("a box with a dead leg must not carry a figure"),
    }
}

#[test]
fn a_mark_carries_the_age_of_its_oldest_leg() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 300)];
    snapshot.captured_us = 5_000_000;
    snapshot.contracts[positions[0].legs[0]].observed_us = Some(4_000_000);
    snapshot.contracts[positions[0].legs[1]].observed_us = Some(1_500_000);
    snapshot.contracts[positions[0].legs[2]].observed_us = Some(4_500_000);
    snapshot.contracts[positions[0].legs[3]].observed_us = Some(4_900_000);

    let outcome = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );
    assert_eq!(
        outcome.marks[0].book_age_us,
        Some(3_500_000),
        "the oldest leg decides the age, not the newest"
    );

    snapshot.contracts[positions[0].legs[3]].observed_us = None;
    let unseen = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );
    assert_eq!(
        unseen.marks[0].book_age_us, None,
        "a leg never observed leaves the age unknown rather than young"
    );
}

fn with_deep_books(
    snapshot: &mut crate::market_data::snapshot::EvaluationSnapshot,
    legs: [usize; BOX_LEGS],
) {
    use crate::dhan::depth_packets::DEEP_LEVELS;
    use crate::dhan::feed_packets::DepthSide;
    use crate::market_data::deep::DeepQuote;

    let mut sorted = legs;
    sorted.sort_unstable();
    for at in sorted {
        let touch = snapshot.contracts[at].depth[0];
        let tick = snapshot.contracts[at].terms.tick_size_units;
        let ladder = |from: Option<i64>, step: i64| -> [DepthSide; DEEP_LEVELS] {
            std::array::from_fn(|level| DepthSide {
                price_units: from.map(|price| price + step * level as i64),
                quantity: 500,
                orders: 1,
            })
        };
        snapshot.deep.push(DeepQuote {
            at,
            security_id: snapshot.contracts[at].security_id,
            bids: ladder(touch.bid.price_units, -tick),
            asks: ladder(touch.ask.price_units, tick),
            live: true,
            revision: 1,
            age_us: Some(0),
        });
    }
}

fn deep_quantity(snapshot: &crate::market_data::snapshot::EvaluationSnapshot) -> MonitoredBox {
    let mut box_held = held(snapshot, 300);
    box_held.position.quantity =
        Quantity::from_units(4_000).expect("more than five levels of 500 hold, less than twenty");
    box_held
}

#[test]
fn a_quantity_five_levels_cannot_close_is_priced_on_the_twenty_level_book() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![deep_quantity(&snapshot)];
    let run = |snapshot: &crate::market_data::snapshot::EvaluationSnapshot| {
        monitor(
            snapshot,
            &positions,
            &settings.exit,
            &settings.per_unit,
            &DHAN_NSE_OPTIONS,
            DrainScope::Nothing,
        )
    };

    let five = run(&snapshot);
    assert_eq!(five.marks[0].book, MarkBook::Feed);
    assert!(
        matches!(five.marks[0].mark, Mark::Unpriced(_)),
        "five levels of 500 cannot close 4,000 units"
    );

    with_deep_books(&mut snapshot, positions[0].legs);
    let twenty = run(&snapshot);
    assert_eq!(twenty.marks[0].book, MarkBook::Depth20);
    assert!(
        matches!(twenty.marks[0].mark, Mark::Priced(_)),
        "twenty levels of 500 close 4,000 units, so the box is priced"
    );
}

#[test]
fn one_leg_without_a_live_twenty_level_book_keeps_the_mark_on_the_feed() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let settings = config(ScanBand::Two, true, 1_200);
    let positions = vec![held(&snapshot, 300)];
    with_deep_books(&mut snapshot, positions[0].legs);
    let dead = snapshot
        .deep
        .iter_mut()
        .find(|deep| deep.at == positions[0].legs[2])
        .expect("the leg has a book");
    dead.live = false;

    let outcome = monitor(
        &snapshot,
        &positions,
        &settings.exit,
        &settings.per_unit,
        &DHAN_NSE_OPTIONS,
        DrainScope::Nothing,
    );

    assert_eq!(
        outcome.marks[0].book,
        MarkBook::Feed,
        "a box is marked on 20 levels only when all four legs have one live"
    );
    assert!(matches!(outcome.marks[0].mark, Mark::Priced(_)));
}

#[path = "monitor_prequote.rs"]
mod prequote;
