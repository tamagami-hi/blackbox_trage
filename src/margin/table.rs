use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::provider::MarginKey;
use crate::control::profiles::ProductKind;
use crate::market_data::snapshot::{EvaluationSnapshot, StrikeSlot};
use crate::strategy::box_math::{BOX_LEGS, Direction, Role};
use crate::strategy::depth::Side;
use crate::strategy::money::{Money, Rate, Rounding};
use crate::strategy::selector::{ScanPlan, ScanWindow};

pub(crate) const PERCENT: i128 = 100;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct WidthKey {
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) width: usize,
    pub(crate) direction: Direction,
    pub(crate) product: ProductKind,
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
    pub(crate) keys: usize,
    pub(crate) version: u64,
    entries: HashMap<WidthKey, Entry>,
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

    pub(crate) fn lookup(&self, key: &WidthKey, now_ms: i64, stale_ms: Option<i64>) -> Lookup {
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

    pub(crate) fn entry(&self, key: &WidthKey) -> Option<&Entry> {
        self.entries.get(key)
    }

    pub(crate) fn recorded(&self, key: WidthKey, entry: Entry) -> Self {
        let mut next = self.clone();
        next.entries.insert(key, entry);
        next.version += 1;
        next
    }

    pub(crate) fn sized(&self, keys: usize) -> Self {
        let mut next = self.clone();
        next.keys = keys;
        next.version += 1;
        next
    }

    pub(crate) fn coverage(&self, now_ms: i64, stale_ms: Option<i64>) -> Coverage {
        let mut coverage = Coverage {
            keys: self.keys,
            ..Coverage::default()
        };
        for entry in self.entries.values() {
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

pub(crate) fn width_key(
    symbol: &Arc<str>,
    expiry: &Arc<str>,
    width: usize,
    direction: Direction,
    product: ProductKind,
) -> WidthKey {
    WidthKey {
        symbol: Arc::clone(symbol),
        expiry: Arc::clone(expiry),
        width,
        direction,
        product,
    }
}

pub(crate) fn width_in_steps(lower_units: i64, upper_units: i64, step_units: i64) -> Option<usize> {
    let span = upper_units.checked_sub(lower_units)?;
    if step_units <= 0 || span <= 0 || span % step_units != 0 {
        return None;
    }
    usize::try_from(span / step_units).ok()
}

pub(crate) fn representatives(
    window: &ScanWindow,
    step_units: i64,
) -> BTreeMap<usize, (usize, usize)> {
    let mut chosen: BTreeMap<usize, (usize, usize, i128)> = BTreeMap::new();
    for &(lower, upper) in &window.pairs {
        let (Some(low), Some(high)) = (window.strikes.get(lower), window.strikes.get(upper)) else {
            continue;
        };
        let Some(width) = width_in_steps(low.strike_units, high.strike_units, step_units) else {
            continue;
        };
        let distance = (i128::from(low.strike_units) + i128::from(high.strike_units)
            - 2 * i128::from(window.centre_units))
        .abs();
        if chosen
            .get(&width)
            .is_none_or(|(_, _, closest)| distance < *closest)
        {
            chosen.insert(width, (lower, upper, distance));
        }
    }
    chosen
        .into_iter()
        .map(|(width, (lower, upper, _))| (width, (lower, upper)))
        .collect()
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
) -> Vec<(WidthKey, Option<MarginKey>)> {
    let mut keys = Vec::new();
    for window in &plan.windows {
        let Some(underlying) = snapshot.underlyings.get(window.underlying) else {
            continue;
        };
        for (width, (lower, upper)) in representatives(window, underlying.strike_step_units) {
            for direction in directions {
                let key = width_key(
                    &underlying.symbol,
                    &underlying.expiry,
                    width,
                    *direction,
                    product,
                );
                let asked = request(
                    snapshot,
                    &window.strikes[lower],
                    &window.strikes[upper],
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
#[path = "../../tests/margin/table.rs"]
mod tests;
