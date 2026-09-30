use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use serde::Serialize;
use tokio::sync::watch;

use crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS;
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::metrics::latency::{SampleRing, Spread};
use crate::metrics::rates::SecondCount;

type Followed = Option<(watch::Receiver<Arc<EvaluationSnapshot>>, Instant)>;

#[derive(Debug, Default)]
pub(crate) struct DepthSlot {
    frames: AtomicU64,
    bytes: AtomicU64,
    last_frame_at_ms: AtomicI64,
    connected_at_ms: AtomicI64,
    lost_at_ms: AtomicI64,
    recovered_at_ms: AtomicI64,
    recovered_in_ms: AtomicI64,
    updates: SecondCount,
    frame_gap: SampleRing,
    decode: SampleRing,
    connect: SampleRing,
}

pub(crate) struct DepthFrame {
    pub(crate) bytes: usize,
    pub(crate) packets: usize,
    pub(crate) gap_us: Option<u64>,
    pub(crate) decode_us: u64,
    pub(crate) at_ms: i64,
}

fn stamp(cell: &AtomicI64) -> Option<i64> {
    Some(cell.load(Ordering::Relaxed)).filter(|at| *at != 0)
}

impl DepthSlot {
    pub(crate) fn connected(&self, took_us: u64, at_ms: i64, carrying: bool) {
        self.connect.record(took_us);
        self.connected_at_ms.store(at_ms, Ordering::Relaxed);
        if !carrying {
            self.idle();
        }
    }

    pub(crate) fn idle(&self) {
        self.lost_at_ms.store(0, Ordering::Relaxed);
    }

    pub(crate) fn lost(&self, at_ms: i64) {
        let _ = self
            .lost_at_ms
            .compare_exchange(0, at_ms, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub(crate) fn frame(&self, frame: &DepthFrame) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(frame.bytes as u64, Ordering::Relaxed);
        self.last_frame_at_ms.store(frame.at_ms, Ordering::Relaxed);
        self.updates
            .add(frame.packets as u64, frame.at_ms.div_euclid(1_000));
        if let Some(gap) = frame.gap_us {
            self.frame_gap.record(gap);
        }
        self.decode.record(frame.decode_us);
        if self.lost_at_ms.load(Ordering::Relaxed) != 0 {
            let lost_at = self.lost_at_ms.swap(0, Ordering::Relaxed);
            if lost_at != 0 {
                self.recovered_in_ms.store(
                    frame.at_ms.saturating_sub(lost_at).max(0),
                    Ordering::Relaxed,
                );
                self.recovered_at_ms.store(frame.at_ms, Ordering::Relaxed);
            }
        }
    }

    pub(crate) fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub(crate) fn last_frame_at_ms(&self) -> Option<i64> {
        stamp(&self.last_frame_at_ms)
    }

    pub(crate) fn heard_at_ms(&self) -> Option<i64> {
        stamp(&self.last_frame_at_ms).max(stamp(&self.connected_at_ms))
    }

    pub(crate) fn recovery(&self) -> Option<(i64, i64)> {
        stamp(&self.recovered_at_ms).map(|at| (at, self.recovered_in_ms.load(Ordering::Relaxed)))
    }

    pub(crate) fn updates_last_second(&self, second: i64) -> u64 {
        self.updates.last_second(second)
    }

    fn reset(&self) {
        for cell in [
            &self.last_frame_at_ms,
            &self.connected_at_ms,
            &self.lost_at_ms,
            &self.recovered_at_ms,
            &self.recovered_in_ms,
        ] {
            cell.store(0, Ordering::Relaxed);
        }
        self.frames.store(0, Ordering::Relaxed);
        self.bytes.store(0, Ordering::Relaxed);
        for ring in [&self.frame_gap, &self.decode, &self.connect] {
            ring.clear();
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct DepthLatencyView {
    pub(crate) first_book: Spread,
    pub(crate) connect: Spread,
    pub(crate) frame_gap: Spread,
    pub(crate) decode: Spread,
    pub(crate) apply: Spread,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Books {
    pub(crate) live: usize,
    pub(crate) oldest_age_ms: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct DepthCells {
    slots: [DepthSlot; MAX_DEPTH_CONNECTIONS],
    updated: SecondCount,
    first_book: SampleRing,
    apply: SampleRing,
    followed: Mutex<Followed>,
}

impl DepthCells {
    pub(crate) fn slot(&self, slot: usize) -> Option<&DepthSlot> {
        self.slots.get(slot)
    }

    pub(crate) fn slots(&self) -> &[DepthSlot] {
        &self.slots
    }

    pub(crate) fn frames(&self) -> u64 {
        self.slots.iter().map(DepthSlot::frames).sum()
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.slots.iter().map(DepthSlot::bytes).sum()
    }

    pub(crate) fn applied(&self, fresh: usize, first_books: &[u64], apply_us: u64, second: i64) {
        self.updated.add(fresh as u64, second);
        for waited in first_books {
            self.first_book.record(*waited);
        }
        self.apply.record(apply_us);
    }

    pub(crate) fn contracts_updated_last_second(&self, second: i64) -> u64 {
        self.updated.last_second(second)
    }

    pub(crate) fn follow(
        &self,
        snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
        since: Instant,
    ) {
        *self.followed.lock().unwrap_or_else(PoisonError::into_inner) = Some((snapshots, since));
    }

    pub(crate) fn latest(&self) -> Option<Arc<EvaluationSnapshot>> {
        self.followed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|(snapshots, _)| Arc::clone(&snapshots.borrow()))
    }

    pub(crate) fn books(&self) -> Books {
        let followed = self.followed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((snapshots, since)) = &*followed else {
            return Books::default();
        };
        let snapshot = Arc::clone(&snapshots.borrow());
        let waited_us = elapsed_us(*since).saturating_sub(snapshot.captured_us);
        drop(followed);
        let mut books = Books::default();
        for book in snapshot.deep.iter().filter(|book| book.live) {
            books.live += 1;
            let age_ms = (book.age_us.unwrap_or(0) + waited_us) / 1_000;
            books.oldest_age_ms = books.oldest_age_ms.max(Some(age_ms));
        }
        books
    }

    pub(crate) fn latency(&self) -> DepthLatencyView {
        let each = |ring: fn(&DepthSlot) -> &SampleRing| {
            let rings: [&SampleRing; MAX_DEPTH_CONNECTIONS] =
                std::array::from_fn(|at| ring(&self.slots[at]));
            Spread::of(&rings)
        };
        DepthLatencyView {
            first_book: Spread::of(&[&self.first_book]),
            connect: each(|slot| &slot.connect),
            frame_gap: each(|slot| &slot.frame_gap),
            decode: each(|slot| &slot.decode),
            apply: Spread::of(&[&self.apply]),
        }
    }

    pub(crate) fn reset(&self) {
        for slot in &self.slots {
            slot.reset();
        }
        self.first_book.clear();
        self.apply.clear();
        *self.followed.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/depth_cells.rs"]
mod tests;
