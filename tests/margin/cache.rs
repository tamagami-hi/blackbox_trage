use super::*;

use crate::strategy::box_math::Direction;

fn key(seed: i32, universe: u64) -> MarginKey {
    MarginKey {
        contract_ids: [seed, seed + 1, seed + 2, seed + 3],
        direction: Direction::Long,
        quantity: 50,
        product: ProductKind::Margin,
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
    other_product.product = ProductKind::Intraday;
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

fn known(rupees: i64, at_ms: i64) -> Estimate {
    Estimate::Known {
        required: Money::from_rupees(rupees),
        observed_at_ms: at_ms,
        source: Source::DhanMulti,
    }
}

fn repriced(seed: i32) -> MarginKey {
    let mut moved = key(seed, 1);
    moved.limit_units = [105, 195, 310, 390];
    moved
}

#[test]
fn a_box_is_asked_once_while_its_question_is_in_flight_however_its_prices_move() {
    let mut cache = MarginCache::default();
    assert_eq!(cache.lookup(key(1, 1)), Lookup::Pending);
    assert_eq!(cache.take_hints().len(), 1);

    assert_eq!(cache.lookup(repriced(1)), Lookup::Pending);
    assert_eq!(cache.lookup(key(1, 1)), Lookup::Pending);
    assert!(
        cache.take_hints().is_empty(),
        "a moving book must not turn one box into a request per tick"
    );

    cache.record(key(1, 1), known(40_000, 0));
    assert_eq!(
        cache.lookup(repriced(1)),
        Lookup::Known(Money::from_rupees(40_000)),
        "the answer belongs to the box, not to the prices it was asked at"
    );
}

#[test]
fn a_box_is_asked_again_only_when_its_refresh_interval_has_passed() {
    let mut cache = MarginCache::default();
    cache.record(key(1, 1), known(40_000, 0));

    cache.set_clock(29_999, 30);
    assert_eq!(
        cache.lookup(key(1, 1)),
        Lookup::Known(Money::from_rupees(40_000))
    );
    assert!(cache.take_hints().is_empty());

    cache.set_clock(30_000, 30);
    assert_eq!(
        cache.lookup(repriced(1)),
        Lookup::Known(Money::from_rupees(40_000)),
        "the last answer stays usable while the refresh is out"
    );
    let asked = cache.take_hints();
    assert_eq!(
        asked,
        vec![repriced(1)],
        "the refresh asks at today's prices"
    );

    cache.set_clock(31_000, 30);
    cache.lookup(key(1, 1));
    assert!(cache.take_hints().is_empty(), "one refresh at a time");

    cache.record(repriced(1), known(41_000, 31_000));
    assert_eq!(
        cache.lookup(key(1, 1)),
        Lookup::Known(Money::from_rupees(41_000))
    );
    assert_eq!(cache.stats().refreshes, 1);

    cache.set_clock(10_000_000, 0);
    cache.lookup(key(1, 1));
    assert!(
        cache.take_hints().is_empty(),
        "0 asks once per box per session"
    );
}

#[test]
fn an_unknown_answer_is_asked_again_after_the_interval_instead_of_never() {
    let mut cache = MarginCache::default();
    cache.record(
        key(1, 1),
        Estimate::Unknown {
            attempted_at_ms: 0,
            detail: "the broker timed out".to_owned(),
        },
    );
    cache.set_clock(60_000, 60);
    assert_eq!(cache.lookup(key(1, 1)), Lookup::Unknown);
    assert_eq!(cache.take_hints().len(), 1);
}

#[test]
fn a_hint_the_channel_could_not_take_is_asked_again() {
    let mut cache = MarginCache::default();
    cache.lookup(key(1, 1));
    let taken = cache.take_hints();
    cache.unsent(&taken);

    cache.lookup(key(1, 1));
    assert_eq!(cache.take_hints(), taken);
}
