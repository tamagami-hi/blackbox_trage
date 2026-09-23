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

    const fn not_built(label: &'static str) -> Self {
        Self {
            label,
            last: Metric::not_built(),
            p50: Metric::not_built(),
            p95: Metric::not_built(),
            p99: Metric::not_built(),
            max: Metric::not_built(),
            samples: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Latency {
    sweep_interval: Ring,
    frame_interval: Ring,
    universe_scan: Ring,
}

impl Latency {
    pub(crate) fn record_sweep_interval(&mut self, micros: u64) {
        self.sweep_interval.record(micros);
    }

    pub(crate) fn record_frame_interval(&mut self, micros: u64) {
        self.frame_interval.record(micros);
    }

    pub(crate) fn record_universe_scan(&mut self, micros: u64) {
        self.universe_scan.record(micros);
    }

    pub(crate) fn frame_interval_p50(&self) -> Option<u64> {
        self.frame_interval.percentile(50)
    }

    pub(crate) fn clear(&mut self) {
        self.sweep_interval.clear();
        self.frame_interval.clear();
        self.universe_scan.clear();
    }

    pub(crate) fn view(&self) -> LatencyView {
        LatencyView {
            sweep_interval: Measurement::from_ring(
                "every instrument updated once",
                &self.sweep_interval,
            ),
            frame_interval: Measurement::from_ring("frame arrival interval", &self.frame_interval),
            universe_scan: Measurement::from_ring("box scan", &self.universe_scan),
            order_placement: Measurement::not_built("order placement"),
            backend: Measurement::not_built("backend total"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct LatencyView {
    pub(crate) sweep_interval: Measurement,
    pub(crate) frame_interval: Measurement,
    pub(crate) universe_scan: Measurement,
    pub(crate) order_placement: Measurement,
    pub(crate) backend: Measurement,
}

#[cfg(test)]
#[path = "../../tests/metrics/latency.rs"]
mod tests;
