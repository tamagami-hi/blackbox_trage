use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::watch;

use crate::dhan::feed_packets::Depth;
use crate::dhan::instruments::master::OptionType;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market::clock::elapsed_us;

use super::contract::ContractTerms;
use super::deep::DeepQuote;
use super::spots::SpotKey;
use super::state::MarketState;

pub(crate) const POOLED_BUFFERS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContractQuote {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
    pub(crate) option_type: OptionType,
    pub(crate) strike_units: i64,
    pub(crate) terms: ContractTerms,
    pub(crate) depth: Depth,
    pub(crate) book_revision: u64,
    pub(crate) book_live: bool,
    pub(crate) observed_us: Option<u64>,
}

impl ContractQuote {
    pub(crate) fn has_two_sided_touch(&self) -> bool {
        self.depth[0].bid.is_available() && self.depth[0].ask.is_available()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StrikeSlot {
    pub(crate) strike_units: i64,
    pub(crate) call: usize,
    pub(crate) put: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct UnderlyingQuote {
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) lot_size: u32,
    pub(crate) strike_step_units: i64,
    pub(crate) spot: SpotKey,
    pub(crate) stock_option: bool,
    pub(crate) strikes: Vec<StrikeSlot>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct CaptureStats {
    pub(crate) sequence: u64,
    pub(crate) copied_contracts: usize,
    pub(crate) tracked_contracts: usize,
    pub(crate) full_copy: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct EvaluationSnapshot {
    pub(crate) sequence: u64,
    pub(crate) generation: u32,
    pub(crate) universe_version: u64,
    pub(crate) captured_us: u64,
    pub(crate) newest_update_us: Option<u64>,
    pub(crate) underlyings: Vec<UnderlyingQuote>,
    pub(crate) contracts: Vec<ContractQuote>,
    pub(crate) deep: Vec<DeepQuote>,
    pub(crate) stats: CaptureStats,
}

impl EvaluationSnapshot {
    pub(crate) fn empty() -> Self {
        Self {
            sequence: 0,
            generation: 0,
            universe_version: 0,
            captured_us: 0,
            newest_update_us: None,
            underlyings: Vec::new(),
            contracts: Vec::new(),
            deep: Vec::new(),
            stats: CaptureStats::default(),
        }
    }

    pub(crate) fn contract(&self, at: usize) -> Option<&ContractQuote> {
        self.contracts.get(at)
    }

    pub(crate) fn deep_book(&self, at: usize) -> Option<&DeepQuote> {
        self.deep
            .binary_search_by_key(&at, |quote| quote.at)
            .ok()
            .and_then(|found| self.deep.get(found))
    }
}

#[derive(Debug)]
pub(crate) struct SnapshotPool {
    idle: Mutex<Vec<EvaluationSnapshot>>,
}

impl SnapshotPool {
    pub(crate) fn new() -> Self {
        Self {
            idle: Mutex::new(Vec::with_capacity(POOLED_BUFFERS)),
        }
    }

    pub(crate) fn take(&self) -> EvaluationSnapshot {
        self.idle
            .lock()
            .ok()
            .and_then(|mut idle| idle.pop())
            .unwrap_or_else(EvaluationSnapshot::empty)
    }

    pub(crate) fn reclaim(&self, published: Arc<EvaluationSnapshot>) {
        let Some(buffer) = Arc::into_inner(published) else {
            return;
        };
        let Ok(mut idle) = self.idle.lock() else {
            return;
        };
        if idle.len() < POOLED_BUFFERS {
            idle.push(buffer);
        }
    }

    #[cfg(test)]
    pub(crate) fn idle_buffers(&self) -> usize {
        self.idle.lock().map_or(0, |idle| idle.len())
    }
}

#[cfg(test)]
#[path = "../../tests/market_data/snapshot.rs"]
mod tests;

#[derive(Debug)]
pub(crate) struct SnapshotPublisher {
    pool: Arc<SnapshotPool>,
    sender: watch::Sender<Arc<EvaluationSnapshot>>,
    floor_us: u64,
    last_capture_us: Option<u64>,
    held_back: bool,
    sequence: u64,
}

impl SnapshotPublisher {
    pub(crate) fn new(floor_us: u64) -> (Self, watch::Receiver<Arc<EvaluationSnapshot>>) {
        let seed = Arc::new(EvaluationSnapshot::empty());
        let (sender, receiver) = watch::channel(Arc::clone(&seed));
        (
            Self {
                pool: Arc::new(SnapshotPool::new()),
                sender,
                floor_us,
                last_capture_us: None,
                held_back: false,
                sequence: 0,
            },
            receiver,
        )
    }

    pub(crate) fn due(&self, now_us: u64) -> bool {
        self.last_capture_us
            .is_none_or(|last| now_us.saturating_sub(last) >= self.floor_us)
    }

    pub(crate) fn capture(&mut self, market: &mut MarketState, since: Instant) -> bool {
        let now_us = elapsed_us(since);
        if !self.due(now_us) {
            self.held_back = true;
            return false;
        }
        self.held_back = false;

        let mut buffer = self.pool.take();
        market.capture_into(&mut buffer, now_us, Instant::now());
        self.sequence = buffer.sequence;
        self.last_capture_us = Some(now_us);

        let previous = self.sender.send_replace(Arc::new(buffer));
        self.pool.reclaim(previous);
        true
    }

    pub(crate) fn held_back_for(&self, now_us: u64) -> Option<std::time::Duration> {
        if !self.held_back {
            return None;
        }
        let due_at = self.last_capture_us?.saturating_add(self.floor_us);
        Some(std::time::Duration::from_micros(
            due_at.saturating_sub(now_us),
        ))
    }

    pub(crate) const fn sequence(&self) -> u64 {
        self.sequence
    }
}
