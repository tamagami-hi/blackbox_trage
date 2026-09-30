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

    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.next = 0;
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

impl Measurement {
    fn from_ring(label: &'static str, ring: &Ring) -> Self {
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

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Latency {
    sweep_interval: Ring,
    frame_interval: Ring,
    selector_pass: Ring,
    margin_call: Ring,
    margin_sweep: Ring,
    quote_call: Ring,
    quote_call_with_spots: Ring,
    universe_scan: Ring,
    order_dispatch: Ring,
    order_acknowledged: Ring,
    order_first_fill: Ring,
    order_final_fill: Ring,
    backend: Ring,
    tick_to_signal: Ring,
    tick_to_established: Ring,
}

impl Latency {
    pub(crate) fn record_sweep_interval(&mut self, micros: u64) {
        self.sweep_interval.record(micros);
    }

    pub(crate) fn record_frame_interval(&mut self, micros: u64) {
        self.frame_interval.record(micros);
    }

    pub(crate) fn record_selector_pass(&mut self, micros: u64) {
        self.selector_pass.record(micros);
    }

    pub(crate) fn record_margin_sweep(&mut self, micros: u64) {
        self.margin_sweep.record(micros);
    }

    pub(crate) fn record_margin_call(&mut self, micros: u64) {
        self.margin_call.record(micros);
    }

    pub(crate) fn record_quote_call(&mut self, micros: u64, riding: bool) {
        if riding {
            self.quote_call_with_spots.record(micros);
        } else {
            self.quote_call.record(micros);
        }
    }

    pub(crate) fn record_universe_scan(&mut self, micros: u64) {
        self.universe_scan.record(micros);
    }

    pub(crate) fn record_leg(&mut self, stage: LegStage, micros: u64) {
        match stage {
            LegStage::Dispatch => self.order_dispatch.record(micros),
            LegStage::Acknowledged => self.order_acknowledged.record(micros),
            LegStage::FirstFill => self.order_first_fill.record(micros),
            LegStage::FinalFill => self.order_final_fill.record(micros),
        }
    }

    pub(crate) fn record_backend(&mut self, micros: u64) {
        self.backend.record(micros);
    }

    pub(crate) fn record_tick_to_signal(&mut self, micros: u64) {
        self.tick_to_signal.record(micros);
    }

    pub(crate) fn record_tick_to_established(&mut self, micros: u64) {
        self.tick_to_established.record(micros);
    }

    pub(crate) fn frame_interval_p50(&self) -> Option<u64> {
        self.frame_interval.percentile(50)
    }

    pub(crate) fn clear(&mut self) {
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
