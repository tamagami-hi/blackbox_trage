use std::time::Instant;

use crate::dhan::depth_packets::{DeepLevels, DeepSide};
use crate::dhan::feed_packets::DepthSide;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DeepBook {
    pub(crate) security_id: i32,
    pub(crate) bids: DeepLevels,
    pub(crate) asks: DeepLevels,
    pub(crate) bid_at: Option<Instant>,
    pub(crate) ask_at: Option<Instant>,
    pub(crate) revision: u64,
    pub(crate) counted_second: Option<i64>,
}

impl DeepBook {
    pub(crate) fn empty(security_id: i32) -> Self {
        Self {
            security_id,
            bids: [DepthSide::default(); crate::dhan::depth_packets::DEEP_LEVELS],
            asks: [DepthSide::default(); crate::dhan::depth_packets::DEEP_LEVELS],
            bid_at: None,
            ask_at: None,
            revision: 0,
            counted_second: None,
        }
    }

    pub(crate) const fn is_live(&self) -> bool {
        self.bid_at.is_some() && self.ask_at.is_some()
    }

    pub(crate) fn updated(self, side: DeepSide, levels: DeepLevels, arrived: Instant) -> Self {
        let revision = self.revision.wrapping_add(1);
        match side {
            DeepSide::Bid => Self {
                bids: levels,
                bid_at: Some(arrived),
                revision,
                ..self
            },
            DeepSide::Ask => Self {
                asks: levels,
                ask_at: Some(arrived),
                revision,
                ..self
            },
        }
    }

    pub(crate) fn age_us(self, now: Instant) -> Option<u64> {
        let bid = self.bid_at?;
        let ask = self.ask_at?;
        let oldest = bid.min(ask);
        Some(now.saturating_duration_since(oldest).as_micros() as u64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DeepQuote {
    pub(crate) at: usize,
    pub(crate) security_id: i32,
    pub(crate) bids: DeepLevels,
    pub(crate) asks: DeepLevels,
    pub(crate) live: bool,
    pub(crate) revision: u64,
    pub(crate) age_us: Option<u64>,
}

#[cfg(test)]
#[path = "../../tests/market_data/deep.rs"]
mod tests;
