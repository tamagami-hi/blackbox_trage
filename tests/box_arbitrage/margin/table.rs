use super::*;

use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::support::{
    STEP, box_ladder, planned, snapshot_of, snapshot_with,
};

fn key(lower_step: i64) -> BoxKey {
    BoxKey {
        symbol: Arc::from("NIFTY"),
        expiry: Arc::from("2026-09-30"),
        lower_strike_units: lower_step * STEP,
        upper_strike_units: (lower_step + 1) * STEP,
        direction: Direction::Long,
        product: ProductKind::Margin,
    }
}

fn keys_for(band: ScanBand, underlyings: usize) -> Vec<(BoxKey, Option<MarginKey>)> {
    let snapshot = snapshot_of(underlyings, 7, 500, &box_ladder);
    let selector = planned(&snapshot, band);
    key_space(
        &snapshot,
        selector.plan().expect("a plan"),
        &[Direction::Long, Direction::Short],
        ProductKind::Margin,
    )
}

#[test]
fn the_key_space_is_one_key_per_exact_box_and_grows_with_the_band() {
    assert_eq!(
        keys_for(ScanBand::One, 1).len(),
        6,
        "3 strikes, 3 pairs, 2 directions"
    );
    assert_eq!(
        keys_for(ScanBand::Two, 1).len(),
        20,
        "5 strikes, 10 pairs, 2 directions"
    );
    assert_eq!(
        keys_for(ScanBand::Three, 1).len(),
        42,
        "7 strikes, 21 pairs, 2 directions"
    );
    assert_eq!(
        keys_for(ScanBand::One, 215).len(),
        1_290,
        "the operator's count for 215 underlyings at ±1"
    );
}

#[test]
fn every_key_asks_for_its_own_contracts_at_the_touch_and_one_lot() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::One);
    let keys = key_space(
        &snapshot,
        selector.plan().expect("a plan"),
        &[Direction::Long],
        ProductKind::Margin,
    );
    let mut seen = std::collections::BTreeSet::new();
    for (key, asked) in &keys {
        assert!(seen.insert(key.clone()), "no two keys name the same box");
        let asked = asked.expect("the fixture prices every leg");
        assert_eq!(asked.quantity, snapshot.underlyings[0].lot_size);
        let lower = snapshot.underlyings[0]
            .strikes
            .iter()
            .find(|slot| slot.strike_units == key.lower_strike_units)
            .expect("the key's lower strike is on the ladder");
        let buy_touch = snapshot.contracts[lower.call].depth[0]
            .ask
            .price_units
            .expect("a touch");
        assert_eq!(
            asked.contract_ids[0], snapshot.contracts[lower.call].security_id,
            "the request names this box's own lower call"
        );
        assert_eq!(
            asked.limit_units[0], buy_touch,
            "a long box buys the lower call, priced at the ask touch and no deeper"
        );
    }
}

#[test]
fn a_measurement_never_answers_for_another_box_even_of_the_same_width() {
    let table = MarginTable::for_day(1)
        .banded(BTreeSet::from([key(1), key(2)]))
        .recorded(
            key(1),
            Entry::Measured {
                per_lot: Money::from_rupees(40_000),
                observed_at_ms: 1_000,
            },
        );
    assert_eq!(
        table.lookup(&key(2), 2_000, None),
        Lookup::Pending,
        "margin is never linear, so a box one step over is unmeasured, not the same"
    );
}

#[test]
fn an_old_measurement_is_stale_and_a_failure_is_unknown_never_zero() {
    let table = MarginTable::for_day(1)
        .banded(BTreeSet::from([key(1), key(2), key(3)]))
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
    let before = MarginTable::for_day(1).banded(BTreeSet::from([key(1)]));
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

#[test]
fn coverage_counts_only_the_boxes_in_the_current_band() {
    let measured = |table: MarginTable, at: i64| {
        table.recorded(
            key(at),
            Entry::Measured {
                per_lot: Money::from_rupees(1),
                observed_at_ms: 1_000,
            },
        )
    };
    let table = measured(measured(measured(MarginTable::for_day(1), 1), 2), 3)
        .banded(BTreeSet::from([key(2), key(3), key(4)]));
    let coverage = table.coverage(2_000, None);
    assert_eq!(
        (coverage.keys, coverage.measured, coverage.unmeasured()),
        (3, 2, 1),
        "a box the band has left stays cached but does not count toward the band's coverage"
    );
}
