use crate::dhan::depth_packets::{DeepLevels, DeepSide};
use crate::dhan::feed_packets::DepthSide;

use super::contract::{Freshness, Stamp};

#[derive(Clone, Copy, Debug)]
pub(crate) struct DeepBook {
    pub(crate) security_id: i32,
    pub(crate) bids: DeepLevels,
    pub(crate) asks: DeepLevels,
    pub(crate) bid_at: Freshness,
    pub(crate) ask_at: Freshness,
    pub(crate) revision: u64,
}

impl DeepBook {
    pub(crate) fn empty(security_id: i32) -> Self {
        Self {
            security_id,
            bids: [DepthSide::default(); crate::dhan::depth_packets::DEEP_LEVELS],
            asks: [DepthSide::default(); crate::dhan::depth_packets::DEEP_LEVELS],
            bid_at: Freshness::default(),
            ask_at: Freshness::default(),
            revision: 0,
        }
    }

    pub(crate) fn updated(self, side: DeepSide, levels: DeepLevels, stamp: Stamp) -> Self {
        let revision = self.revision.wrapping_add(1);
        match side {
            DeepSide::Bid => Self {
                bids: levels,
                bid_at: self.bid_at.mark(stamp),
                revision,
                ..self
            },
            DeepSide::Ask => Self {
                asks: levels,
                ask_at: self.ask_at.mark(stamp),
                revision,
                ..self
            },
        }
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
    pub(crate) observed_us: Option<u64>,
}

#[cfg(test)]
#[path = "../../tests/market_data/deep.rs"]
mod tests;
