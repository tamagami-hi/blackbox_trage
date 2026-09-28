use super::*;

use crate::common::money::Money;

fn key(width: i64) -> BoxKey {
    BoxKey {
        symbol: Arc::from("NIFTY"),
        expiry: Arc::from("2026-09-30"),
        lower_strike_units: 2_400_000_000,
        upper_strike_units: 2_400_000_000 + width * 5_000_000,
        direction: Direction::Long,
        product: ProductKind::Margin,
    }
}

fn asked() -> Option<MarginKey> {
    Some(MarginKey {
        contract_ids: [1, 2, 3, 4],
        direction: Direction::Long,
        quantity: 75,
        product: ProductKind::Margin,
        limit_units: [1, 1, 1, 1],
    })
}

fn measured(at_ms: i64) -> Entry {
    Entry::Measured {
        per_lot: Money::from_rupees(40_000),
        observed_at_ms: at_ms,
    }
}

#[test]
fn a_never_measured_key_goes_first_then_the_oldest_that_is_due() {
    let keys = vec![(key(1), asked()), (key(2), asked()), (key(3), asked())];
    let table = MarginTable::for_day(1)
        .recorded(key(1), measured(5_000))
        .recorded(key(3), measured(1_000));

    assert_eq!(
        next(&keys, &table, 100_000, Some(10_000)),
        Some(1),
        "the second box was never measured"
    );

    let full = table.recorded(key(2), measured(9_000));
    assert_eq!(
        next(&keys, &full, 100_000, Some(10_000)),
        Some(2),
        "every key is due, so the oldest measurement goes next"
    );
}

#[test]
fn a_refresh_of_zero_measures_each_key_once_per_session() {
    let keys = vec![(key(1), asked())];
    let table = MarginTable::for_day(1).recorded(key(1), measured(1));
    assert_eq!(next(&keys, &table, i64::MAX / 2, None), None);
}

#[test]
fn a_failed_key_waits_out_its_backoff_and_an_unpriceable_key_is_skipped() {
    let keys = vec![(key(1), asked()), (key(2), None)];
    let table = MarginTable::for_day(1).recorded(key(1), Entry::Failed { attempted_at_ms: 0 });

    assert_eq!(next(&keys, &table, FAILED_RETRY_MS - 1, None), None);
    assert_eq!(next(&keys, &table, FAILED_RETRY_MS, None), Some(0));
}

#[test]
fn a_throttled_measure_records_nothing_so_the_box_is_asked_again_at_once() {
    use crate::dhan::rate_limit::Refusal;

    assert_eq!(
        measured_entry(&Ok(Money::from_rupees(40_000)), 7_000),
        Some(measured(7_000)),
        "a measured box is recorded with the moment it was read"
    );
    assert_eq!(
        measured_entry(&Err(Refusal::Failed("timed out".to_owned())), 7_000),
        Some(Entry::Failed {
            attempted_at_ms: 7_000
        }),
        "a real failure blocks the box for its backoff"
    );
    assert_eq!(
        measured_entry(&Err(Refusal::Throttled("HTTP 429".to_owned())), 7_000),
        None,
        "a 429 is Dhan refusing the call, not a box that cannot be measured, so nothing is \
         written and the rotation asks again once the pause has passed"
    );
}
