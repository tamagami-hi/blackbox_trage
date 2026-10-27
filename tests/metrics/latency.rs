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
fn every_series_is_now_wired_so_an_empty_ring_reads_as_waiting_not_unbuilt() {
    let view = Latency::default().view();
    for measurement in [
        view.sweep_interval,
        view.selector_pass,
        view.margin_call,
        view.universe_scan,
        view.order_dispatch,
        view.order_acknowledged,
        view.order_first_fill,
        view.order_final_fill,
        view.backend,
        view.tick_to_signal,
        view.tick_to_established,
    ] {
        assert_eq!(
            measurement.last.capability,
            Capability::Built,
            "{} has a recorder, so an empty ring is waiting rather than unbuilt",
            measurement.label
        );
        assert_eq!(measurement.last.value, None);
    }
}

#[test]
fn each_leg_stage_lands_in_its_own_series() {
    let latency = Latency::default();
    latency.record_leg(LegStage::Dispatch, 1_100);
    latency.record_leg(LegStage::Acknowledged, 2_200);
    latency.record_leg(LegStage::FirstFill, 3_300);
    latency.record_leg(LegStage::FinalFill, 4_400);
    latency.record_backend(5_500);

    let view = latency.view();
    assert_eq!(view.order_dispatch.last.value, Some(1_100));
    assert_eq!(view.order_acknowledged.last.value, Some(2_200));
    assert_eq!(view.order_first_fill.last.value, Some(3_300));
    assert_eq!(view.order_final_fill.last.value, Some(4_400));
    assert_eq!(view.backend.last.value, Some(5_500));
    assert_eq!(view.order_dispatch.samples, 1);
}

#[test]
fn the_reset_clears_the_order_series_with_the_rest() {
    let latency = Latency::default();
    latency.record_leg(LegStage::Dispatch, 10);
    latency.record_backend(20);
    latency.clear();

    let view = latency.view();
    assert_eq!(view.order_dispatch.last.value, None);
    assert_eq!(view.backend.last.value, None);
    assert_eq!(view.order_dispatch.samples, 0);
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
    let latency = Latency::default();
    latency.record_sweep_interval(120);
    assert_eq!(latency.view().sweep_interval.last.value, Some(120));

    latency.clear();
    let view = latency.view();
    assert_eq!(view.sweep_interval.last.value, None);
    assert_eq!(view.sweep_interval.samples, 0);
}

#[test]
fn the_two_interval_rings_are_independent() {
    let latency = Latency::default();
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

    for measurement in [view.sweep_interval, view.frame_interval, view.universe_scan] {
        assert_eq!(
            measurement.last.capability,
            Capability::Built,
            "{} is wired, so an empty ring is waiting and not unbuilt",
            measurement.label
        );
        assert_eq!(measurement.last.value, None);
    }
}

#[test]
fn a_gap_longer_than_a_trading_session_is_recorded_whole() {
    const SESSION_US: u64 = 6 * 3_600 * 1_000_000 + 15 * 60 * 1_000_000;

    let latency = Latency::default();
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

#[test]
fn the_margin_sweep_is_measured_once_a_rotation_completes() {
    let latency = Latency::default();
    assert_eq!(
        latency.view().margin_sweep.samples,
        0,
        "no sweep has completed yet"
    );
    assert_eq!(
        latency.view().margin_sweep.last.capability,
        Capability::Built
    );

    latency.record_margin_sweep(43_000_000);
    let sweep = latency.view().margin_sweep;
    assert_eq!(sweep.last.value, Some(43_000_000));
    assert_eq!(sweep.samples, 1);
}

#[test]
fn the_selector_and_margin_rows_keep_their_own_samples() {
    let latency = Latency::default();
    latency.record_selector_pass(40);
    latency.record_selector_pass(900);
    latency.record_margin_call(61_000);

    let view = latency.view();
    assert_eq!(view.selector_pass.samples, 2);
    assert_eq!(view.selector_pass.p50.value, Some(40));
    assert_eq!(view.selector_pass.p99.value, Some(900));
    assert_eq!(view.margin_call.last.value, Some(61_000));
    assert_eq!(view.universe_scan.samples, 0);

    latency.record_tick_to_signal(900);
    latency.record_tick_to_established(40_000);
    assert_eq!(latency.view().tick_to_signal.samples, 1);
    assert_eq!(latency.view().tick_to_established.last.value, Some(40_000));

    latency.clear();
    assert_eq!(latency.view().tick_to_signal.samples, 0);
    assert_eq!(latency.view().tick_to_established.samples, 0);
    assert_eq!(latency.view().selector_pass.samples, 0);
    assert_eq!(latency.view().margin_call.samples, 0);
}
