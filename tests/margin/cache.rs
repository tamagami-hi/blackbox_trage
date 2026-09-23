use super::*;

use crate::strategy::box_math::Direction;

fn key(seed: i32, universe: u64) -> MarginKey {
    MarginKey {
        contract_ids: [seed, seed + 1, seed + 2, seed + 3],
        direction: Direction::Long,
        quantity: 50,
        product: Product::Margin,
        limit_units: [100, 200, 300, 400],
        universe_version: universe,
    }
}

#[test]
fn a_miss_records_a_bounded_request_hint() {
    let mut cache = MarginCache::default();

    assert_eq!(cache.lookup(key(1, 1)), Lookup::Pending);
    assert_eq!(cache.stats().pending_hints, 1);
    assert_eq!(cache.stats().misses, 1);

    for seed in 0..(MAX_PENDING_HINTS as i32 + 20) {
        cache.lookup(key(seed * 10, 1));
    }
    assert_eq!(
        cache.stats().pending_hints,
        MAX_PENDING_HINTS,
        "a busy pass must not queue an unbounded number of broker requests"
    );
}

#[test]
fn taking_the_hints_empties_them_so_they_are_not_asked_for_twice() {
    let mut cache = MarginCache::default();
    cache.lookup(key(1, 1));
    cache.lookup(key(5, 1));

    let hints = cache.take_hints();

    assert_eq!(hints.len(), 2);
    assert_eq!(cache.stats().pending_hints, 0);
}

#[test]
fn recording_an_estimate_clears_its_hint_and_answers_the_next_lookup() {
    let mut cache = MarginCache::default();
    cache.lookup(key(1, 1));

    cache.record(
        key(1, 1),
        Estimate::Known {
            required: Money::from_rupees(40_000),
            observed_at_ms: 7,
            source: Source::DhanMulti,
        },
    );

    assert_eq!(cache.stats().pending_hints, 0);
    assert_eq!(
        cache.lookup(key(1, 1)),
        Lookup::Known(Money::from_rupees(40_000))
    );
    assert_eq!(cache.stats().known, 1);
}

#[test]
fn a_different_quantity_or_direction_is_a_different_estimate() {
    let mut cache = MarginCache::default();
    cache.record(
        key(1, 1),
        Estimate::Known {
            required: Money::from_rupees(40_000),
            observed_at_ms: 7,
            source: Source::DhanMulti,
        },
    );

    let mut other_direction = key(1, 1);
    other_direction.direction = Direction::Short;
    assert_eq!(cache.lookup(other_direction), Lookup::Pending);

    let mut other_quantity = key(1, 1);
    other_quantity.quantity = 100;
    assert_eq!(cache.lookup(other_quantity), Lookup::Pending);

    let mut other_product = key(1, 1);
    other_product.product = Product::Intraday;
    assert_eq!(cache.lookup(other_product), Lookup::Pending);
}

#[test]
fn a_new_universe_discards_estimates_priced_against_the_old_one() {
    let mut cache = MarginCache::default();
    cache.record(
        key(1, 1),
        Estimate::Known {
            required: Money::from_rupees(40_000),
            observed_at_ms: 7,
            source: Source::DhanMulti,
        },
    );
    cache.lookup(key(9, 1));
    assert_eq!(cache.stats().known, 1);

    cache.invalidate_universe(2);

    assert_eq!(cache.stats().known, 0);
    assert_eq!(cache.stats().pending_hints, 0);
    assert_eq!(cache.lookup(key(1, 2)), Lookup::Pending);
}

#[test]
fn an_unknown_estimate_is_counted_apart_from_a_miss() {
    let mut cache = MarginCache::default();
    cache.record(
        key(1, 1),
        Estimate::Unknown {
            attempted_at_ms: 7,
            detail: "the broker refused".to_owned(),
        },
    );

    assert_eq!(cache.lookup(key(1, 1)), Lookup::Unknown);
    assert_eq!(cache.stats().unknown, 1);
    assert_eq!(cache.stats().unknowns, 1);
    assert_eq!(cache.stats().misses, 0);
}
