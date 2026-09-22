use super::*;

use crate::metrics::Capability;

#[test]
fn an_empty_ring_reports_waiting_rather_than_zero() {
    let ring = Ring::default();
    assert_eq!(ring.len(), 0);
    assert_eq!(ring.last(), None);
    assert_eq!(ring.percentile(50), None);

    let view = Latency::default().view();
    assert_eq!(view.sweep_interval.last.value, None);
    assert_eq!(view.sweep_interval.last.capability, Capability::Built);
    assert_eq!(view.sweep_interval.samples, 0);
}

#[test]
fn an_unbuilt_measurement_is_distinguishable_from_one_that_is_merely_waiting() {
    let view = Latency::default().view();
    assert_eq!(view.sweep_interval.last.capability, Capability::Built);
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
    for value in 0..300u64 {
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
    latency.record_sweep_interval(120);
    assert_eq!(latency.view().sweep_interval.last.value, Some(120));

    latency.clear();
    let view = latency.view();
    assert_eq!(view.sweep_interval.last.value, None);
    assert_eq!(view.sweep_interval.samples, 0);
}

#[test]
fn the_two_interval_rings_are_independent() {
    let mut latency = Latency::default();
    latency.record_sweep_interval(1_000_000);
    latency.record_sweep_interval(1_020_000);
    latency.record_frame_interval(420);

    let view = latency.view();
    assert_eq!(view.sweep_interval.samples, 2);
    assert_eq!(view.sweep_interval.last.value, Some(1_020_000));
    assert_eq!(
        view.frame_interval.samples, 1,
        "a frame gap must not land in the instrument ring; they answer different questions"
    );
    assert_eq!(
        view.frame_interval.last.value,
        Some(420),
        "sub-millisecond frame cadence has to survive as microseconds"
    );

    latency.clear();
    assert_eq!(latency.view().sweep_interval.samples, 0);
    assert_eq!(latency.view().frame_interval.samples, 0);
}

#[test]
fn both_interval_rings_are_measured_rather_than_declared_unbuilt() {
    let view = Latency::default().view();

    for measurement in [view.sweep_interval, view.frame_interval] {
        assert_eq!(
            measurement.last.capability,
            Capability::Built,
            "{} is wired, so an empty ring is waiting and not unbuilt",
            measurement.label
        );
        assert_eq!(measurement.last.value, None);
    }
    for measurement in [view.universe_scan, view.order_placement, view.backend] {
        assert_eq!(measurement.last.capability, Capability::NotBuilt);
    }
}

#[test]
fn a_gap_longer_than_a_trading_session_is_recorded_whole() {
    const SESSION_US: u64 = 6 * 3_600 * 1_000_000 + 15 * 60 * 1_000_000;

    let mut latency = Latency::default();
    latency.record_sweep_interval(SESSION_US);
    latency.record_frame_interval(SESSION_US);

    let view = latency.view();
    assert_eq!(
        view.sweep_interval.last.value,
        Some(SESSION_US),
        "a leg that goes quiet for the whole session must report the real gap; microseconds in a \
         u32 would have saturated at 71 minutes and understated it"
    );
    assert_eq!(view.frame_interval.last.value, Some(SESSION_US));
    assert!(
        SESSION_US > u64::from(u32::MAX),
        "the session is longer than a u32 of microseconds can hold, which is why this matters"
    );
}
