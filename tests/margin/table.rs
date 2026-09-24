use super::*;

use crate::strategy::selector::ScanBand;
use crate::watcher::support::{box_ladder, planned, snapshot_with};

fn key(width: usize) -> WidthKey {
    WidthKey {
        symbol: Arc::from("NIFTY"),
        expiry: Arc::from("2026-09-30"),
        width,
        direction: Direction::Long,
        product: ProductKind::Margin,
    }
}

#[test]
fn a_representative_pair_straddles_the_centre_and_stays_inside_the_ladder() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let strikes = &snapshot.underlyings[0].strikes;
    assert_eq!(representative(strikes, 1), Some((3, 4)));
    assert_eq!(representative(strikes, 2), Some((2, 4)));
    assert_eq!(
        representative(strikes, 6),
        Some((0, 6)),
        "the widest box spans the ladder"
    );
    assert_eq!(
        representative(strikes, 7),
        None,
        "no pair is seven steps wide in seven strikes"
    );
    assert_eq!(representative(strikes, 0), None);
}

#[test]
fn the_key_space_is_width_by_direction_per_underlying_not_every_pair() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let keys = key_space(
        &snapshot,
        plan,
        &[Direction::Long, Direction::Short],
        ProductKind::Margin,
    );

    let widths = plan.windows[0].strikes.len() - 1;
    assert_eq!(
        keys.len(),
        widths * 2,
        "one key per width and direction, at one lot"
    );
    assert!(
        keys.iter().all(|(_, asked)| asked
            .as_ref()
            .is_some_and(|ask| ask.quantity == snapshot.underlyings[0].lot_size)),
        "every request is priced at exactly one lot"
    );
}

#[test]
fn an_old_measurement_is_stale_and_a_failure_is_unknown_never_zero() {
    let table = MarginTable::for_day(1)
        .sized(3)
        .recorded(
            key(1),
            Entry::Measured {
                per_lot: Money::from_rupees(40_000),
                observed_at_ms: 1_000,
            },
        )
        .recorded(
            key(2),
            Entry::Failed {
                attempted_at_ms: 1_000,
            },
        );

    assert_eq!(
        table.lookup(&key(1), 2_000, Some(60_000)),
        Lookup::Known(Money::from_rupees(40_000))
    );
    assert_eq!(table.lookup(&key(1), 70_000, Some(60_000)), Lookup::Unknown);
    assert_eq!(
        table.lookup(&key(1), 70_000, None),
        Lookup::Known(Money::from_rupees(40_000))
    );
    assert_eq!(table.lookup(&key(2), 2_000, None), Lookup::Unknown);
    assert_eq!(table.lookup(&key(3), 2_000, None), Lookup::Pending);

    let coverage = table.coverage(70_000, Some(60_000));
    assert_eq!(
        (
            coverage.measured,
            coverage.stale,
            coverage.failed,
            coverage.unmeasured()
        ),
        (0, 1, 1, 1),
        "measured, stale and unmeasured are three different answers"
    );
}

#[test]
fn recording_publishes_a_new_table_and_leaves_the_old_one_untouched() {
    let before = MarginTable::for_day(1).sized(1);
    let after = before.recorded(
        key(1),
        Entry::Measured {
            per_lot: Money::from_rupees(1),
            observed_at_ms: 1,
        },
    );
    assert_eq!(before.lookup(&key(1), 2, None), Lookup::Pending);
    assert!(after.version > before.version);
}
