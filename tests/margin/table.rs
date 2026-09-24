use super::*;

use crate::strategy::selector::ScanBand;
use crate::watcher::support::{STEP, box_ladder, planned, snapshot_with};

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
fn a_width_is_counted_in_strike_steps_and_an_off_grid_span_has_none() {
    assert_eq!(width_in_steps(0, 300, 100), Some(3));
    assert_eq!(width_in_steps(0, 250, 100), None);
    assert_eq!(width_in_steps(300, 0, 100), None);
    assert_eq!(width_in_steps(0, 0, 100), None);
    assert_eq!(width_in_steps(0, 300, 0), None);
}

#[test]
fn a_representative_pair_sits_closest_to_the_centre_and_a_tie_goes_lower() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let window = &selector.plan().expect("a plan").windows[0];

    let chosen = representatives(window, STEP);

    assert_eq!(chosen.len(), 6, "one pair for each width from 1 to 6");
    assert_eq!(chosen.get(&1), Some(&(2, 3)));
    assert_eq!(chosen.get(&2), Some(&(2, 4)));
    assert_eq!(
        chosen.get(&6),
        Some(&(0, 6)),
        "the widest box spans the ladder"
    );
}

#[test]
fn a_strike_missing_from_the_window_does_not_shrink_the_width_of_the_boxes_around_it() {
    let mut snapshot = snapshot_with(7, 500, &box_ladder);
    let gap = snapshot.underlyings[0].strikes[4];
    snapshot.contracts[gap.call].book_live = false;
    let selector = planned(&snapshot, ScanBand::Three);
    let window = &selector.plan().expect("a plan").windows[0];
    assert_eq!(window.strikes.len(), 6);

    let chosen = representatives(window, STEP);
    let (lower, upper) = chosen[&2];

    assert_eq!(
        window.strikes[upper].strike_units - window.strikes[lower].strike_units,
        2 * STEP,
        "a width-2 key must be measured on a pair two strike steps apart"
    );
    assert!(
        chosen.iter().all(|(width, (lower, upper))| {
            window.strikes[*upper].strike_units - window.strikes[*lower].strike_units
                == STEP * *width as i64
        }),
        "no key may be measured on a pair whose real width differs from its own"
    );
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
