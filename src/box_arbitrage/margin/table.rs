use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Direction, Role};
use crate::box_arbitrage::strategy::selector::ScanPlan;
use crate::common::depth::Side;
use crate::common::money::{Money, PRICE_UNITS_PER_RUPEE, Rate, Rounding};
use crate::control::profiles::ProductKind;
use crate::dhan::margin_calculator::MarginKey;
use crate::market_data::snapshot::{EvaluationSnapshot, StrikeSlot, UnderlyingQuote};

pub(crate) const PERCENT: i128 = 100;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct BoxKey {
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) direction: Direction,
    pub(crate) product: ProductKind,
}

impl BoxKey {
    pub(crate) fn describe(&self) -> String {
        format!(
            "{} {} {}-{} {}",
            self.symbol,
            self.expiry,
            i128::from(self.lower_strike_units) / PRICE_UNITS_PER_RUPEE,
            i128::from(self.upper_strike_units) / PRICE_UNITS_PER_RUPEE,
            self.direction.label()
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Entry {
    Measured { per_lot: Money, observed_at_ms: i64 },
    Failed { attempted_at_ms: i64 },
}

impl Entry {
    pub(crate) const fn at_ms(&self) -> i64 {
        match self {
            Self::Measured { observed_at_ms, .. } => *observed_at_ms,
            Self::Failed { attempted_at_ms } => *attempted_at_ms,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Lookup {
    Known(Money),
    Unknown,
    Pending,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Coverage {
    pub(crate) keys: usize,
    pub(crate) measured: usize,
    pub(crate) stale: usize,
    pub(crate) failed: usize,
    pub(crate) oldest_ms: Option<i64>,
}

impl Coverage {
    pub(crate) const fn unmeasured(&self) -> usize {
        self.keys
            .saturating_sub(self.measured)
            .saturating_sub(self.stale)
            .saturating_sub(self.failed)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MarginTable {
    pub(crate) day: i64,
    pub(crate) version: u64,
    band: Arc<BTreeSet<BoxKey>>,
    entries: HashMap<BoxKey, Entry>,
}

pub(crate) fn stale(observed_at_ms: i64, now_ms: i64, stale_ms: Option<i64>) -> bool {
    stale_ms.is_some_and(|bound| now_ms.saturating_sub(observed_at_ms) >= bound)
}

impl MarginTable {
    pub(crate) fn for_day(day: i64) -> Self {
        Self {
            day,
            ..Self::default()
        }
    }

    pub(crate) fn lookup(&self, key: &BoxKey, now_ms: i64, stale_ms: Option<i64>) -> Lookup {
        match self.entries.get(key) {
            None => Lookup::Pending,
            Some(Entry::Failed { .. }) => Lookup::Unknown,
            Some(Entry::Measured {
                per_lot,
                observed_at_ms,
            }) => {
                if stale(*observed_at_ms, now_ms, stale_ms) {
                    Lookup::Unknown
                } else {
                    Lookup::Known(*per_lot)
                }
            }
        }
    }

    pub(crate) fn entry(&self, key: &BoxKey) -> Option<&Entry> {
        self.entries.get(key)
    }

    pub(crate) fn recorded(&self, key: BoxKey, entry: Entry) -> Self {
        let mut next = self.clone();
        next.entries.insert(key, entry);
        next.version += 1;
        next
    }

    pub(crate) fn banded(&self, band: BTreeSet<BoxKey>) -> Self {
        let mut next = self.clone();
        next.band = Arc::new(band);
        next.version += 1;
        next
    }

    pub(crate) fn added_by(&self, band: &BTreeSet<BoxKey>) -> usize {
        band.difference(&self.band).count()
    }

    pub(crate) fn holds_band(&self, band: &BTreeSet<BoxKey>) -> bool {
        *self.band == *band
    }

    pub(crate) fn coverage(&self, now_ms: i64, stale_ms: Option<i64>) -> Coverage {
        let mut coverage = Coverage {
            keys: self.band.len(),
            ..Coverage::default()
        };
        for entry in self.band.iter().filter_map(|key| self.entries.get(key)) {
            match entry {
                Entry::Measured { observed_at_ms, .. } => {
                    if stale(*observed_at_ms, now_ms, stale_ms) {
                        coverage.stale += 1;
                    } else {
                        coverage.measured += 1;
                    }
                    coverage.oldest_ms = Some(
                        coverage
                            .oldest_ms
                            .map_or(*observed_at_ms, |oldest| oldest.min(*observed_at_ms)),
                    );
                }
                Entry::Failed { .. } => coverage.failed += 1,
            }
        }
        coverage
    }
}

pub(crate) fn required(per_lot: Money, lots: u32, pad_percent: u32) -> Option<Money> {
    let lots = Money::from_units(per_lot.units().checked_mul(i128::from(lots))?);
    lots.scaled(Rate::new(i128::from(pad_percent), PERCENT), Rounding::Paise)
}

pub(crate) fn box_key(
    underlying: &UnderlyingQuote,
    lower_strike_units: i64,
    upper_strike_units: i64,
    direction: Direction,
    product: ProductKind,
) -> BoxKey {
    BoxKey {
        symbol: Arc::clone(&underlying.symbol),
        expiry: Arc::clone(&underlying.expiry),
        lower_strike_units,
        upper_strike_units,
        direction,
        product,
    }
}

fn leg_price(snapshot: &EvaluationSnapshot, at: usize, side: Side) -> Option<i64> {
    let touch = snapshot.contract(at)?.depth[0];
    match side {
        Side::Buy => touch.ask.price_units,
        Side::Sell => touch.bid.price_units,
    }
}

fn request(
    snapshot: &EvaluationSnapshot,
    lower: &StrikeSlot,
    upper: &StrikeSlot,
    direction: Direction,
    lot_size: u32,
    product: ProductKind,
) -> Option<MarginKey> {
    let legs = [lower.call, upper.call, upper.put, lower.put];
    let mut contract_ids = [0; BOX_LEGS];
    let mut limit_units = [0; BOX_LEGS];
    for (at, role) in Role::ORDER.into_iter().enumerate() {
        contract_ids[at] = snapshot.contract(legs[at])?.security_id;
        limit_units[at] = leg_price(snapshot, legs[at], role.entry_side(direction))?;
    }
    Some(MarginKey {
        contract_ids,
        direction,
        quantity: lot_size,
        product,
        limit_units,
    })
}

pub(crate) fn key_space(
    snapshot: &EvaluationSnapshot,
    plan: &ScanPlan,
    directions: &[Direction],
    product: ProductKind,
) -> Vec<(BoxKey, Option<MarginKey>)> {
    let mut keys = Vec::new();
    for window in &plan.windows {
        let Some(underlying) = snapshot.underlyings.get(window.underlying) else {
            continue;
        };
        for &(lower, upper) in &window.pairs {
            let (Some(low), Some(high)) = (window.strikes.get(lower), window.strikes.get(upper))
            else {
                continue;
            };
            for direction in directions {
                let key = box_key(
                    underlying,
                    low.strike_units,
                    high.strike_units,
                    *direction,
                    product,
                );
                let asked = request(
                    snapshot,
                    low,
                    high,
                    *direction,
                    underlying.lot_size,
                    product,
                );
                keys.push((key, asked));
            }
        }
    }
    keys
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/table.rs"]
mod tests;
