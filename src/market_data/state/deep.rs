use std::collections::BTreeSet;
use std::time::Instant;

use super::MarketState;
use crate::dhan::depth_waiting::Taken;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::deep::{DeepBook, DeepQuote};
use crate::market_data::routing::{Location, Route};
use crate::market_data::snapshot::EvaluationSnapshot;

impl MarketState {
    pub(crate) fn apply_deep(&mut self, taken: Taken) -> usize {
        self.coverage.deep_malformed += taken.counts.malformed;
        self.coverage.deep_unordered += taken.counts.unordered;
        self.coverage.deep_unrouted += taken.counts.unrouted;
        self.coverage.deep_superseded += taken.superseded;
        let mut routed = 0;
        for (sided, arrived) in taken.packets {
            self.coverage.deep_packets += 1;
            let watched = self
                .flat_of(sided.segment, sided.security_id)
                .filter(|flat| self.deep_watched.contains(flat));
            let Some(flat) = watched else {
                self.coverage.deep_unrouted += 1;
                continue;
            };
            let book = self
                .deep
                .get(&flat)
                .copied()
                .unwrap_or_else(|| DeepBook::empty(sided.security_id));
            self.deep
                .insert(flat, book.updated(sided.side, arrived.levels, arrived.at));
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

    pub(super) fn write_deep(&self, buffer: &mut EvaluationSnapshot, now: Instant) {
        buffer.deep.clear();
        for (flat, book) in &self.deep {
            buffer.deep.push(DeepQuote {
                at: *flat,
                security_id: book.security_id,
                bids: book.bids,
                asks: book.asks,
                live: book.bid_at.is_some() && book.ask_at.is_some(),
                revision: book.revision,
                age_us: book.age_us(now),
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/market_data/state_deep.rs"]
mod tests;
