use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use serde::Serialize;

const CAPACITY: usize = 256;

#[derive(Debug)]
pub(crate) struct LeadRing {
    samples: [AtomicI64; CAPACITY],
    written: AtomicU64,
}

impl Default for LeadRing {
    fn default() -> Self {
        Self {
            samples: std::array::from_fn(|_| AtomicI64::new(0)),
            written: AtomicU64::new(0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct Lead {
    pub(crate) p50: Option<i64>,
    pub(crate) p90: Option<i64>,
    pub(crate) samples: usize,
}

impl LeadRing {
    pub(crate) fn record(&self, lead: i64) {
        let at = self.written.load(Ordering::Relaxed);
        self.samples[(at % CAPACITY as u64) as usize].store(lead, Ordering::Relaxed);
        self.written.store(at.wrapping_add(1), Ordering::Release);
    }

    pub(crate) fn lead(&self) -> Lead {
        let written = self.written.load(Ordering::Acquire);
        let held = written.min(CAPACITY as u64) as usize;
        let mut samples: Vec<i64> = (0..held)
            .map(|at| self.samples[at].load(Ordering::Relaxed))
            .collect();
        samples.sort_unstable();
        let rank = |percentile: usize| {
            samples
                .get((percentile * samples.len()).div_ceil(100).saturating_sub(1))
                .copied()
        };
        Lead {
            p50: rank(50),
            p90: rank(90),
            samples: samples.len(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/metrics/leads.rs"]
mod tests;
