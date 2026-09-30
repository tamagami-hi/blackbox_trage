use std::time::Instant;

use super::feed_packets::decode_frame;
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::SnapshotPublisher;
use crate::market_data::{Coverage, MarketState};
use crate::server::state::EngineState;

pub(crate) struct FrameClock {
    since: Instant,
    origin_ms: i64,
    previous_us: Option<u64>,
    sweeps: Vec<u64>,
    seen: u64,
}

pub(crate) struct Applied {
    pub(crate) now_us: u64,
    pub(crate) coverage: Coverage,
    pub(crate) disconnect: Option<i16>,
}

impl FrameClock {
    pub(crate) fn new(since: Instant, origin_ms: i64) -> Self {
        Self {
            since,
            origin_ms,
            previous_us: None,
            sweeps: Vec::with_capacity(8),
            seen: 0,
        }
    }

    pub(crate) const fn seen(&self) -> u64 {
        self.seen
    }

    fn arrived(&mut self) -> (u64, Option<u64>) {
        self.seen += 1;
        let now_us = elapsed_us(self.since);
        let gap = frame_gap(self.previous_us, now_us);
        self.previous_us = Some(now_us);
        (now_us, gap)
    }

    pub(crate) fn binary(
        &mut self,
        data: &[u8],
        market: &mut MarketState,
        publisher: &mut SnapshotPublisher,
        state: &EngineState,
    ) -> Applied {
        let (now_us, gap) = self.arrived();
        let frame = decode_frame(data);
        self.sweeps.clear();
        let disconnect = market.apply_frame(&frame, now_us, &mut self.sweeps);
        market.drain_touches(|tally| state.touched(tally));
        let coverage = market.coverage();
        state.feed_frame(data.len(), coverage, &self.sweeps, gap, self.origin_ms);
        if publisher.capture(market, self.since) {
            state.feed_snapshot(publisher.sequence());
        }
        Applied {
            now_us,
            coverage,
            disconnect,
        }
    }

    pub(crate) fn text(&mut self, bytes: usize, market: &MarketState, state: &EngineState) {
        let (_, gap) = self.arrived();
        state.feed_frame(bytes, market.coverage(), &[], gap, self.origin_ms);
    }
}

pub(crate) fn frame_gap(previous_us: Option<u64>, now_us: u64) -> Option<u64> {
    previous_us.map(|previous| now_us.saturating_sub(previous))
}

#[cfg(test)]
#[path = "../../tests/dhan/feed_loop.rs"]
mod tests;
