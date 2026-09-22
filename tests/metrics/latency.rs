use super::*;

use crate::metrics::Capability;

#[test]
fn an_empty_ring_reports_waiting_rather_than_zero() {
    let ring = Ring::default();
    assert_eq!(ring.len(), 0);
    assert_eq!(ring.last(), None);
    assert_eq!(ring.percentile(50), None);

    let view = Latency::default().view();
    assert_eq!(view.tick_interval.last.value, None);
    assert_eq!(view.tick_interval.last.capability, Capability::Built);
    assert_eq!(view.tick_interval.samples, 0);
}

#[test]
fn an_unbuilt_measurement_is_distinguishable_from_one_that_is_merely_waiting() {
    let view = Latency::default().view();
    assert_eq!(view.tick_interval.last.capability, Capability::Built);
    assert_eq!(view.universe_scan.last.capability, Capability::NotBuilt);
    assert_eq!(view.order_placement.last.capability, Capability::NotBuilt);
    assert_eq!(view.backend.last.capability, Capability::NotBuilt);
}

#[test]
fn last_follows_the_most_recent_sample() {
    let mut ring = Ring::default();
    for value in [7, 9, 4] {
        ring.record(value);
    }
    assert_eq!(ring.last(), Some(4));
    assert_eq!(ring.len(), 3);
}

#[test]
fn percentiles_are_taken_over_sorted_samples() {
    let mut ring = Ring::default();
    for value in 1..=100 {
        ring.record(value);
    }
    assert_eq!(ring.percentile(0), Some(1));
    assert_eq!(ring.percentile(50), Some(50));
    assert_eq!(ring.percentile(99), Some(99));
    assert_eq!(ring.percentile(100), Some(100));
}

#[test]
fn a_single_sample_is_every_percentile() {
    let mut ring = Ring::default();
    ring.record(42);
    assert_eq!(ring.percentile(50), Some(42));
    assert_eq!(ring.percentile(99), Some(42));
}

#[test]
fn the_ring_wraps_and_keeps_only_the_most_recent_window() {
    let mut ring = Ring::default();
    for value in 0..300u32 {
        ring.record(value);
    }
    assert_eq!(ring.len(), 256);
    assert_eq!(ring.last(), Some(299));
    assert_eq!(
        ring.percentile(0),
        Some(44),
        "the oldest 44 samples must have been evicted"
    );
}

#[test]
fn clearing_returns_the_ring_to_waiting() {
    let mut latency = Latency::default();
    latency.record_tick_interval(120);
    assert_eq!(latency.view().tick_interval.last.value, Some(120));

    latency.clear();
    let view = latency.view();
    assert_eq!(view.tick_interval.last.value, None);
    assert_eq!(view.tick_interval.samples, 0);
}
