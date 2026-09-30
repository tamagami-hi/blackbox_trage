use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use super::Metric;

const CAPACITY: usize = 256;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ring {
    samples: [u64; CAPACITY],
    len: usize,
    next: usize,
}

impl Default for Ring {
    fn default() -> Self {
        Self {
            samples: [0; CAPACITY],
            len: 0,
            next: 0,
        }
    }
}

impl Ring {
    pub(crate) fn record(&mut self, micros: u64) {
        self.samples[self.next] = micros;
        self.next = (self.next + 1) % CAPACITY;
        self.len = (self.len + 1).min(CAPACITY);
    }

    pub(crate) fn last(&self) -> Option<u64> {
        if self.len == 0 {
            return None;
        }
        let index = (self.next + CAPACITY - 1) % CAPACITY;
        Some(self.samples[index])
    }

    pub(crate) fn percentile(&self, percentile: u32) -> Option<u64> {
        if self.len == 0 {
            return None;
        }
        let mut sorted = [0u64; CAPACITY];
        sorted[..self.len].copy_from_slice(&self.samples[..self.len]);
        let window = &mut sorted[..self.len];
        window.sort_unstable();
        let rank = if percentile == 0 {
            0
        } else {
            (u64::from(percentile) * self.len as u64).div_ceil(100) as usize - 1
        };
        Some(window[rank.min(self.len - 1)])
    }

    pub(crate) fn largest(&self) -> Option<u64> {
        (self.len > 0).then(|| self.samples[..self.len].iter().copied().max())?
    }

    pub(crate) const fn len(&self) -> usize {
        self.len
    }
}

#[derive(Debug)]
pub(crate) struct SampleRing {
    samples: [AtomicU64; CAPACITY],
    written: AtomicU64,
}

impl Default for SampleRing {
    fn default() -> Self {
        Self {
            samples: std::array::from_fn(|_| AtomicU64::new(0)),
            written: AtomicU64::new(0),
        }
    }
}

impl SampleRing {
    pub(crate) fn record(&self, micros: u64) {
        let at = self.written.load(Ordering::Relaxed);
        self.samples[(at % CAPACITY as u64) as usize].store(micros, Ordering::Relaxed);
        self.written.store(at.wrapping_add(1), Ordering::Release);
    }

    pub(crate) fn copy(&self) -> Ring {
        let written = self.written.load(Ordering::Acquire);
        let held = written.min(CAPACITY as u64);
        let mut ring = Ring::default();
        for back in (1..=held).rev() {
            let at = written - back;
            ring.record(self.samples[(at % CAPACITY as u64) as usize].load(Ordering::Relaxed));
        }
        ring
    }

    pub(crate) fn written(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }

    pub(crate) fn clear(&self) {
        self.written.store(0, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Measurement {
    pub(crate) label: &'static str,
    pub(crate) last: Metric<u64>,
    pub(crate) p50: Metric<u64>,
    pub(crate) p95: Metric<u64>,
    pub(crate) p99: Metric<u64>,
    pub(crate) max: Metric<u64>,
    pub(crate) samples: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct Spread {
    pub(crate) p50: Option<u64>,
    pub(crate) p99: Option<u64>,
    pub(crate) worst: Option<u64>,
    pub(crate) samples: usize,
}

impl Spread {
    pub(crate) fn of(rings: &[&SampleRing]) -> Self {
        let mut samples = Vec::new();
        for shared in rings {
            let ring = shared.copy();
            samples.extend_from_slice(&ring.samples[..ring.len]);
        }
        samples.sort_unstable();
        let rank = |percentile: usize| {
            samples
                .get((percentile * samples.len()).div_ceil(100).saturating_sub(1))
                .copied()
        };
        Self {
            p50: rank(50),
            p99: rank(99),
            worst: samples.last().copied(),
            samples: samples.len(),
        }
    }
}

impl Measurement {
    fn from_ring(label: &'static str, shared: &SampleRing) -> Self {
        let ring = shared.copy();
        Self {
            label,
            last: Metric::from_option(ring.last()),
            p50: Metric::from_option(ring.percentile(50)),
            p95: Metric::from_option(ring.percentile(95)),
            p99: Metric::from_option(ring.percentile(99)),
            max: Metric::from_option(ring.largest()),
            samples: ring.len(),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Latency {
    sweep_interval: SampleRing,
    frame_interval: SampleRing,
    selector_pass: SampleRing,
    margin_call: SampleRing,
    margin_sweep: SampleRing,
    quote_call: SampleRing,
    quote_call_with_spots: SampleRing,
    universe_scan: SampleRing,
    order_dispatch: SampleRing,
    order_acknowledged: SampleRing,
    order_first_fill: SampleRing,
    order_final_fill: SampleRing,
    backend: SampleRing,
    tick_to_signal: SampleRing,
    tick_to_established: SampleRing,
}

impl Latency {
    pub(crate) fn record_sweep_interval(&self, micros: u64) {
        self.sweep_interval.record(micros);
    }

    pub(crate) fn record_frame_interval(&self, micros: u64) {
        self.frame_interval.record(micros);
    }

    pub(crate) fn record_selector_pass(&self, micros: u64) {
        self.selector_pass.record(micros);
    }

    pub(crate) fn record_margin_sweep(&self, micros: u64) {
        self.margin_sweep.record(micros);
    }

    pub(crate) fn record_margin_call(&self, micros: u64) {
        self.margin_call.record(micros);
    }

    pub(crate) fn record_quote_call(&self, micros: u64, riding: bool) {
        if riding {
            self.quote_call_with_spots.record(micros);
        } else {
            self.quote_call.record(micros);
        }
    }

    pub(crate) fn record_universe_scan(&self, micros: u64) {
        self.universe_scan.record(micros);
    }

    pub(crate) fn record_leg(&self, stage: LegStage, micros: u64) {
        match stage {
            LegStage::Dispatch => self.order_dispatch.record(micros),
            LegStage::Acknowledged => self.order_acknowledged.record(micros),
            LegStage::FirstFill => self.order_first_fill.record(micros),
            LegStage::FinalFill => self.order_final_fill.record(micros),
        }
    }

    pub(crate) fn record_backend(&self, micros: u64) {
        self.backend.record(micros);
    }

    pub(crate) fn record_tick_to_signal(&self, micros: u64) {
        self.tick_to_signal.record(micros);
    }

    pub(crate) fn record_tick_to_established(&self, micros: u64) {
        self.tick_to_established.record(micros);
    }

    pub(crate) fn clear(&self) {
        self.sweep_interval.clear();
        self.frame_interval.clear();
        self.selector_pass.clear();
        self.margin_call.clear();
        self.margin_sweep.clear();
        self.quote_call.clear();
        self.quote_call_with_spots.clear();
        self.universe_scan.clear();
        self.order_dispatch.clear();
        self.order_acknowledged.clear();
        self.order_first_fill.clear();
        self.order_final_fill.clear();
        self.backend.clear();
        self.tick_to_signal.clear();
        self.tick_to_established.clear();
    }

    pub(crate) fn written(&self) -> u64 {
        [
            &self.sweep_interval,
            &self.frame_interval,
            &self.selector_pass,
            &self.margin_call,
            &self.margin_sweep,
            &self.quote_call,
            &self.quote_call_with_spots,
            &self.universe_scan,
            &self.order_dispatch,
            &self.order_acknowledged,
            &self.order_first_fill,
            &self.order_final_fill,
            &self.backend,
            &self.tick_to_signal,
            &self.tick_to_established,
        ]
        .iter()
        .fold(0, |total, ring| total.wrapping_add(ring.written()))
    }

    pub(crate) fn view(&self) -> LatencyView {
        LatencyView {
            sweep_interval: Measurement::from_ring(
                "every instrument updated once",
                &self.sweep_interval,
            ),
            frame_interval: Measurement::from_ring("frame arrival interval", &self.frame_interval),
            selector_pass: Measurement::from_ring("selector pass", &self.selector_pass),
            margin_sweep: Measurement::from_ring("full sweep", &self.margin_sweep),
            margin_call: Measurement::from_ring("one box round trip", &self.margin_call),
            quote_call: Measurement::from_ring("Dhan's quote round trip", &self.quote_call),
            quote_call_with_spots: Measurement::from_ring(
                "Dhan's quote round trip, spots riding",
                &self.quote_call_with_spots,
            ),
            universe_scan: Measurement::from_ring("evaluation pass", &self.universe_scan),
            order_dispatch: Measurement::from_ring(
                LegStage::Dispatch.label(),
                &self.order_dispatch,
            ),
            order_acknowledged: Measurement::from_ring(
                LegStage::Acknowledged.label(),
                &self.order_acknowledged,
            ),
            order_first_fill: Measurement::from_ring(
                LegStage::FirstFill.label(),
                &self.order_first_fill,
            ),
            order_final_fill: Measurement::from_ring(
                LegStage::FinalFill.label(),
                &self.order_final_fill,
            ),
            backend: Measurement::from_ring("command round trip", &self.backend),
            tick_to_signal: Measurement::from_ring("tick to signal", &self.tick_to_signal),
            tick_to_established: Measurement::from_ring(
                "tick to established",
                &self.tick_to_established,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct LatencyView {
    pub(crate) sweep_interval: Measurement,
    pub(crate) frame_interval: Measurement,
    pub(crate) selector_pass: Measurement,
    pub(crate) margin_sweep: Measurement,
    pub(crate) margin_call: Measurement,
    pub(crate) quote_call: Measurement,
    pub(crate) quote_call_with_spots: Measurement,
    pub(crate) universe_scan: Measurement,
    pub(crate) order_dispatch: Measurement,
    pub(crate) order_acknowledged: Measurement,
    pub(crate) order_first_fill: Measurement,
    pub(crate) order_final_fill: Measurement,
    pub(crate) backend: Measurement,
    pub(crate) tick_to_signal: Measurement,
    pub(crate) tick_to_established: Measurement,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LegStage {
    Dispatch,
    Acknowledged,
    FirstFill,
    FinalFill,
}

impl LegStage {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Dispatch => "leg dispatch",
            Self::Acknowledged => "leg acknowledgement",
            Self::FirstFill => "leg first fill",
            Self::FinalFill => "leg final fill",
        }
    }
}

#[cfg(test)]
#[path = "../../tests/metrics/latency.rs"]
mod tests;
