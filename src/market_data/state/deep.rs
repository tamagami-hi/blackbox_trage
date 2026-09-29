use std::collections::BTreeSet;

use super::MarketState;
use crate::dhan::depth_packets::DeepFrame;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::contract::Stamp;
use crate::market_data::deep::{DeepBook, DeepQuote};
use crate::market_data::routing::{Location, Route};
use crate::market_data::snapshot::EvaluationSnapshot;

impl MarketState {
    pub(crate) fn apply_deep(&mut self, frame: &DeepFrame, now_us: u64) -> usize {
        self.coverage.deep_malformed += frame.malformed + frame.length_mismatch;
        self.coverage.deep_unordered += frame.unordered;
        self.coverage.deep_unrouted += frame.unknown_segment + frame.unsupported;
        let stamp = Stamp {
            monotonic_us: now_us,
            generation: self.generation,
        };
        let mut routed = 0;
        for packet in &frame.packets {
            self.coverage.deep_packets += 1;
            let watched = self
                .flat_of(packet.segment, packet.security_id)
                .filter(|flat| self.deep_watched.contains(flat));
            let Some(flat) = watched else {
                self.coverage.deep_unrouted += 1;
                continue;
            };
            let book = self
                .deep
                .get(&flat)
                .copied()
                .unwrap_or_else(|| DeepBook::empty(packet.security_id));
            self.deep
                .insert(flat, book.updated(packet.side, packet.levels, stamp));
            routed += 1;
        }
        self.coverage.deep_routed += routed as u64;
        routed
    }

    pub(crate) fn watch_deep(&mut self, subscribed: &BTreeSet<(ExchangeSegment, i32)>) {
        let watched: BTreeSet<usize> = subscribed
            .iter()
            .filter_map(|(segment, security_id)| self.flat_of(*segment, *security_id))
            .collect();
        self.deep.retain(|flat, _| watched.contains(flat));
        self.deep_watched = watched;
        self.coverage.deep_books = self.deep_watched.len();
    }

    fn flat_of(&self, segment: ExchangeSegment, security_id: i32) -> Option<usize> {
        match self.routes.get(&Route {
            segment,
            security_id,
        })? {
            Location::Contract { flat, .. } => Some(*flat),
            Location::Retained { at } => Some(self.ladder_contracts + at),
            Location::Spot { .. } => None,
        }
    }

    pub(super) fn write_deep(&self, buffer: &mut EvaluationSnapshot) {
        buffer.deep.clear();
        for (flat, book) in &self.deep {
            let bid = book.bid_at.observed_at(self.generation);
            let ask = book.ask_at.observed_at(self.generation);
            buffer.deep.push(DeepQuote {
                at: *flat,
                security_id: book.security_id,
                bids: book.bids,
                asks: book.asks,
                live: bid.is_some() && ask.is_some(),
                revision: book.revision,
                observed_us: bid.zip(ask).map(|(bid, ask)| bid.min(ask)),
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/market_data/state_deep.rs"]
mod tests;
