use std::sync::Arc;

use super::MarketState;
use crate::dhan::instruments::master::ChainKind;
use crate::market_data::contract::ContractState;
use crate::market_data::snapshot::{
    CaptureStats, ContractQuote, EvaluationSnapshot, StrikeSlot, UnderlyingQuote,
};

impl MarketState {
    pub(crate) fn capture_into(
        &mut self,
        buffer: &mut EvaluationSnapshot,
        now_us: u64,
        now: std::time::Instant,
    ) {
        let written_at = buffer.sequence;
        let latest = written_at == self.sequence;
        self.sequence += 1;
        let full_copy = buffer.generation != self.generation
            || buffer.universe_version != self.universe_version
            || buffer.contracts.len() != self.total_contracts
            || buffer.underlyings.len() != self.underlyings.len();

        let (copied_contracts, copied_underlyings) = if full_copy {
            self.write_everything(buffer);
            (self.total_contracts, self.underlyings.len())
        } else if latest {
            (self.write_dirty(buffer), self.dirty_spots.len())
        } else {
            self.write_since(buffer, written_at)
        };

        self.write_deep(buffer, now);
        buffer.sequence = self.sequence;
        buffer.generation = self.generation;
        buffer.universe_version = self.universe_version;
        buffer.captured_us = now_us;
        buffer.newest_update_us = self.newest_update_us;
        buffer.stats = CaptureStats {
            sequence: self.sequence,
            copied_contracts,
            copied_underlyings,
            tracked_contracts: self.total_contracts,
            full_copy,
            capture_us: 0,
            newest_update_age_us: self.newest_update_us.map(|at| now_us.saturating_sub(at)),
        };
        self.clear_dirty();
    }

    fn write_everything(&self, buffer: &mut EvaluationSnapshot) {
        buffer.contracts.clear();
        buffer.contracts.reserve(self.total_contracts);
        buffer.underlyings.clear();
        buffer.underlyings.reserve(self.underlyings.len());

        for underlying in &self.underlyings {
            let mut slots = Vec::with_capacity(underlying.strikes.len());
            for (at, pair) in underlying.strikes.iter().enumerate() {
                let call = underlying.contract_base + at * 2;
                slots.push(StrikeSlot {
                    strike_units: pair.strike_units,
                    call,
                    put: call + 1,
                });
                buffer
                    .contracts
                    .push(self.project(pair.strike_units, &pair.call));
                buffer
                    .contracts
                    .push(self.project(pair.strike_units, &pair.put));
            }
            buffer.underlyings.push(UnderlyingQuote {
                symbol: Arc::clone(&underlying.symbol),
                expiry: Arc::clone(&underlying.expiry),
                lot_size: underlying.lot_size,
                strike_step_units: underlying.strike_step_units,
                subscribed_atm_units: underlying.subscribed_atm_units,
                spot_units: underlying.spot.last_price_units,
                spot_live: underlying.spot.quote_at.is_live(self.generation),
                stock_option: matches!(underlying.kind, ChainKind::Stock),
                strikes: slots,
            });
        }
        for held in &self.retained {
            buffer
                .contracts
                .push(self.project(held.strike_units, &held.contract));
        }
    }

    fn write_dirty(&self, buffer: &mut EvaluationSnapshot) -> usize {
        for &flat in &self.dirty_contracts {
            let Some((strike_units, contract)) = self.contract_at(flat) else {
                continue;
            };
            if let Some(slot) = buffer.contracts.get_mut(flat) {
                *slot = self.project(strike_units, contract);
            }
        }
        for &at in &self.dirty_spots {
            self.write_spot(buffer, at);
        }
        self.dirty_contracts.len()
    }

    fn write_since(&self, buffer: &mut EvaluationSnapshot, written_at: u64) -> (usize, usize) {
        let mut contracts = 0;
        for (flat, changed) in self.contract_changed.iter().enumerate() {
            if *changed <= written_at {
                continue;
            }
            let Some((strike_units, contract)) = self.contract_at(flat) else {
                continue;
            };
            if let Some(slot) = buffer.contracts.get_mut(flat) {
                *slot = self.project(strike_units, contract);
                contracts += 1;
            }
        }
        let mut spots = 0;
        for (at, changed) in self.spot_changed.iter().enumerate() {
            if *changed > written_at {
                self.write_spot(buffer, at);
                spots += 1;
            }
        }
        (contracts, spots)
    }

    fn write_spot(&self, buffer: &mut EvaluationSnapshot, at: usize) {
        let Some(underlying) = self.underlyings.get(at) else {
            return;
        };
        if let Some(quote) = buffer.underlyings.get_mut(at) {
            quote.spot_units = underlying.spot.last_price_units;
            quote.spot_live = underlying.spot.quote_at.is_live(self.generation);
            quote.subscribed_atm_units = underlying.subscribed_atm_units;
        }
    }

    fn contract_at(&self, flat: usize) -> Option<(i64, &ContractState)> {
        if let Some(at) = flat.checked_sub(self.ladder_contracts) {
            return self
                .retained
                .get(at)
                .map(|held| (held.strike_units, &held.contract));
        }
        let underlying = self.underlyings.iter().find(|underlying| {
            flat >= underlying.contract_base
                && flat < underlying.contract_base + underlying.strikes.len() * 2
        })?;
        let offset = flat - underlying.contract_base;
        let pair = underlying.strikes.get(offset / 2)?;
        let contract = if offset.is_multiple_of(2) {
            &pair.call
        } else {
            &pair.put
        };
        Some((pair.strike_units, contract))
    }

    fn project(&self, strike_units: i64, contract: &ContractState) -> ContractQuote {
        ContractQuote {
            segment: contract.segment,
            security_id: contract.security_id,
            option_type: contract.option_type,
            strike_units,
            terms: contract.terms,
            depth: contract.depth,
            book_revision: contract.book_revision,
            book_live: contract.depth_at.is_live(self.generation),
            observed_us: contract.last_update_at.observed_at(self.generation),
        }
    }
}
