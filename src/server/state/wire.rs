use crate::metrics::leads::LeadRing;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use tokio::sync::watch;

use super::depth_cells::DepthCells;
use super::trust::{AgreementCells, TouchCells};
use super::watcher_pass::WatcherReport;
use crate::box_arbitrage::execution::executioner::ExecutionReport;
use crate::box_arbitrage::strategy::selector::SelectorSummary;
use crate::box_arbitrage::watcher::evaluator::MissedBox;
use crate::market_data::{Coverage, Staleness};
use crate::metrics::latency::Latency;
use crate::metrics::limits::OrderSecond;

const COVERAGE_CELLS: usize = 31;
const NO_TIME: u64 = u64::MAX;

#[derive(Debug)]
pub(crate) struct CoverageCells {
    cells: [AtomicU64; COVERAGE_CELLS],
}

impl Default for CoverageCells {
    fn default() -> Self {
        Self {
            cells: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }
}

fn staleness_cells(staleness: &Staleness) -> [u64; 3] {
    [
        staleness.oldest_at_us.unwrap_or(NO_TIME),
        staleness.missing as u64,
        staleness.tracked as u64,
    ]
}

fn staleness_of(cells: &[u64]) -> Staleness {
    Staleness {
        oldest_at_us: (cells[0] != NO_TIME).then_some(cells[0]),
        missing: cells[1] as usize,
        tracked: cells[2] as usize,
    }
}

fn flattened(coverage: &Coverage) -> [u64; COVERAGE_CELLS] {
    let [activity_at, activity_missing, activity_tracked] = staleness_cells(&coverage.activity);
    let [books_at, books_missing, books_tracked] = staleness_cells(&coverage.books);
    [
        coverage.contracts_live as u64,
        coverage.depth_live as u64,
        coverage.updated_last_second as u64,
        coverage.updates_last_second as u64,
        coverage.updates_this_tick as u64,
        coverage.sweep_seen as u64,
        coverage.sweeps_completed,
        activity_at,
        activity_missing,
        activity_tracked,
        books_at,
        books_missing,
        books_tracked,
        coverage.packets,
        coverage.unsupported,
        coverage.unrouted,
        coverage.malformed,
        coverage.length_mismatch,
        coverage.depth_unordered,
        coverage.negative_quantity,
        coverage.deep_packets,
        coverage.deep_routed,
        coverage.deep_unrouted,
        coverage.deep_malformed,
        coverage.deep_unordered,
        coverage.deep_superseded,
        coverage.deep_books as u64,
        coverage.deep_length_mismatch,
        coverage.deep_unknown_segment,
        coverage.deep_unsupported,
        coverage.deep_compared as u64,
    ]
}

fn coverage_of(cells: &[u64; COVERAGE_CELLS]) -> Coverage {
    Coverage {
        contracts_live: cells[0] as usize,
        depth_live: cells[1] as usize,
        updated_last_second: cells[2] as usize,
        updates_last_second: cells[3] as usize,
        updates_this_tick: cells[4] as usize,
        sweep_seen: cells[5] as usize,
        sweeps_completed: cells[6],
        activity: staleness_of(&cells[7..10]),
        books: staleness_of(&cells[10..13]),
        packets: cells[13],
        unsupported: cells[14],
        unrouted: cells[15],
        malformed: cells[16],
        length_mismatch: cells[17],
        depth_unordered: cells[18],
        negative_quantity: cells[19],
        deep_packets: cells[20],
        deep_routed: cells[21],
        deep_unrouted: cells[22],
        deep_malformed: cells[23],
        deep_unordered: cells[24],
        deep_superseded: cells[25],
        deep_books: cells[26] as usize,
        deep_length_mismatch: cells[27],
        deep_unknown_segment: cells[28],
        deep_unsupported: cells[29],
        deep_compared: cells[30] as usize,
    }
}

impl CoverageCells {
    pub(crate) fn store(&self, coverage: &Coverage) {
        for (cell, value) in self.cells.iter().zip(flattened(coverage)) {
            cell.store(value, Ordering::Relaxed);
        }
    }

    pub(crate) fn load(&self) -> Coverage {
        coverage_of(&std::array::from_fn(|at| {
            self.cells[at].load(Ordering::Relaxed)
        }))
    }
}

#[derive(Debug, Default)]
pub(crate) struct FeedCells {
    frames: AtomicU64,
    bytes: AtomicU64,
    last_frame_at_ms: AtomicI64,
    origin_ms: AtomicI64,
    captured: AtomicU64,
    lost: AtomicBool,
    coverage: CoverageCells,
}

impl FeedCells {
    pub(crate) fn frame(&self, bytes: usize, at_ms: i64, origin_ms: i64, coverage: &Coverage) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes as u64, Ordering::Relaxed);
        self.last_frame_at_ms.store(at_ms, Ordering::Relaxed);
        self.origin_ms.store(origin_ms, Ordering::Relaxed);
        self.coverage.store(coverage);
    }

    pub(crate) fn connected(&self, origin_ms: i64, coverage: &Coverage) {
        self.origin_ms.store(origin_ms, Ordering::Relaxed);
        self.coverage.store(coverage);
    }

    pub(crate) fn captured(&self, sequence: u64) {
        self.captured.store(sequence, Ordering::Relaxed);
    }

    pub(crate) fn lost(&self) {
        self.lost.store(true, Ordering::Release);
    }

    pub(crate) fn recovered(&self) -> bool {
        self.lost.load(Ordering::Relaxed) && self.lost.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub(crate) fn last_frame_at_ms(&self) -> Option<i64> {
        Some(self.last_frame_at_ms.load(Ordering::Relaxed)).filter(|at| *at != 0)
    }

    pub(crate) fn origin_ms(&self) -> i64 {
        self.origin_ms.load(Ordering::Relaxed)
    }

    pub(crate) fn capture_sequence(&self) -> u64 {
        self.captured.load(Ordering::Relaxed)
    }

    pub(crate) fn coverage(&self) -> Coverage {
        self.coverage.load()
    }

    pub(crate) fn reset(&self) {
        self.frames.store(0, Ordering::Relaxed);
        self.bytes.store(0, Ordering::Relaxed);
        self.last_frame_at_ms.store(0, Ordering::Relaxed);
        self.lost.store(false, Ordering::Relaxed);
        self.coverage.store(&Coverage::default());
    }
}

pub(crate) struct Sighted {
    pub(crate) at_ms: i64,
    pub(crate) boxes: Vec<MissedBox>,
}

pub(crate) struct Wire {
    pub(crate) feed: FeedCells,
    pub(crate) depth: DepthCells,
    pub(crate) touches: TouchCells,
    pub(crate) agreement: AgreementCells,
    pub(crate) margin_gaps: LeadRing,
    pub(crate) latency: Latency,
    pub(crate) orders: OrderSecond,
    pub(crate) watcher: watch::Sender<Arc<WatcherReport>>,
    pub(crate) execution: watch::Sender<Arc<Option<ExecutionReport>>>,
    pub(crate) selector: watch::Sender<SelectorSummary>,
    sighted: mpsc::Sender<Sighted>,
    sightings: Mutex<mpsc::Receiver<Sighted>>,
    passes: AtomicU64,
    reports: AtomicU64,
    selections: AtomicU64,
}

impl Default for Wire {
    fn default() -> Self {
        let (sighted, sightings) = mpsc::channel();
        Self {
            feed: FeedCells::default(),
            depth: DepthCells::default(),
            touches: TouchCells::default(),
            agreement: AgreementCells::default(),
            margin_gaps: LeadRing::default(),
            latency: Latency::default(),
            orders: OrderSecond::default(),
            watcher: watch::Sender::new(Arc::new(WatcherReport::Idle)),
            execution: watch::Sender::new(Arc::new(None)),
            selector: watch::Sender::new(SelectorSummary::default()),
            sighted,
            sightings: Mutex::new(sightings),
            passes: AtomicU64::new(0),
            reports: AtomicU64::new(0),
            selections: AtomicU64::new(0),
        }
    }
}

impl Wire {
    pub(crate) fn next_pass(&self) -> u64 {
        self.passes.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(crate) fn reported(&self) {
        self.reports.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn selected(&self) {
        self.selections.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn sighted(&self, at_ms: i64, boxes: Vec<MissedBox>) {
        let _ = self.sighted.send(Sighted { at_ms, boxes });
    }

    pub(crate) fn sightings(&self) -> Vec<Sighted> {
        self.sightings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .try_iter()
            .collect()
    }

    pub(crate) fn discard_sightings(&self) {
        self.sightings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .try_iter()
            .for_each(drop);
    }

    pub(crate) fn activity(&self) -> u64 {
        [
            self.feed.frames(),
            self.feed.capture_sequence(),
            self.depth.frames(),
            self.passes.load(Ordering::Relaxed),
            self.reports.load(Ordering::Relaxed),
            self.selections.load(Ordering::Relaxed),
            self.latency.written(),
        ]
        .iter()
        .fold(0, |total, count| total.wrapping_add(*count))
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/wire.rs"]
mod tests;
