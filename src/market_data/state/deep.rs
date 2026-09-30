use std::collections::BTreeSet;
use std::time::Instant;

use super::MarketState;
use crate::dhan::depth_waiting::Taken;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::deep::{DeepBook, DeepQuote};
use crate::market_data::routing::{Location, Route};
use crate::market_data::snapshot::EvaluationSnapshot;

#[derive(Debug, Default)]
pub(crate) struct DeepApplied {
    pub(crate) routed: usize,
    pub(crate) fresh: usize,
    pub(crate) first_books: Vec<u64>,
}

impl MarketState {
    pub(crate) fn apply_deep(&mut self, taken: Taken, second: i64) -> DeepApplied {
        let coverage = &mut self.coverage;
        coverage.deep_malformed += taken.counts.malformed;
        coverage.deep_length_mismatch += taken.counts.length_mismatch;
        coverage.deep_unknown_segment += taken.counts.unknown_segment;
        coverage.deep_unsupported += taken.counts.unsupported;
        coverage.deep_unordered += taken.counts.unordered;
        coverage.deep_superseded += taken.superseded;
        for ((segment, security_id), at) in taken.subscribed {
            if let Some(flat) = self.flat_of(segment, security_id) {
                self.deep_subscribed.insert(flat, at);
            }
        }
        let mut applied = DeepApplied::default();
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
            let mut next = book.updated(sided.side, arrived.levels, arrived.at);
            if next.counted_second != Some(second) {
                next.counted_second = Some(second);
                applied.fresh += 1;
            }
            if !book.is_live()
                && next.is_live()
                && let Some(asked) = self.deep_subscribed.remove(&flat)
            {
                applied
                    .first_books
                    .push(arrived.at.saturating_duration_since(asked).as_micros() as u64);
            }
            self.deep.insert(flat, next);
            applied.routed += 1;
        }
        self.coverage.deep_routed += applied.routed as u64;
        applied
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
