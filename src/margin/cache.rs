use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::control::profiles::ProductKind;
use crate::strategy::box_math::{BOX_LEGS, Direction};
use crate::strategy::money::Money;

pub(crate) const MAX_PENDING_HINTS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum Product {
    Margin,
    Intraday,
}

impl Product {
    pub(crate) const fn of(kind: ProductKind) -> Self {
        match kind {
            ProductKind::Margin => Self::Margin,
            ProductKind::Intraday => Self::Intraday,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Margin => "MARGIN",
            Self::Intraday => "INTRADAY",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct MarginKey {
    pub(crate) contract_ids: [i32; BOX_LEGS],
    pub(crate) direction: Direction,
    pub(crate) quantity: u32,
    pub(crate) product: Product,
    pub(crate) limit_units: [i64; BOX_LEGS],
    pub(crate) universe_version: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Source {
    DhanMulti,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Estimate {
    Known {
        required: Money,
        observed_at_ms: i64,
        source: Source,
    },
    Unknown {
        attempted_at_ms: i64,
        detail: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Lookup {
    Known(Money),
    Unknown,
    Pending,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct MarginBox {
    contract_ids: [i32; BOX_LEGS],
    direction: Direction,
    quantity: u32,
    product: Product,
    universe_version: u64,
}

impl MarginKey {
    pub(crate) const fn margin_box(&self) -> MarginBox {
        MarginBox {
            contract_ids: self.contract_ids,
            direction: self.direction,
            quantity: self.quantity,
            product: self.product,
            universe_version: self.universe_version,
        }
    }
}

impl Estimate {
    const fn at_ms(&self) -> i64 {
        match self {
            Self::Known { observed_at_ms, .. } => *observed_at_ms,
            Self::Unknown {
                attempted_at_ms, ..
            } => *attempted_at_ms,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MarginCache {
    entries: HashMap<MarginBox, Estimate>,
    hints: BTreeMap<MarginBox, MarginKey>,
    asked: BTreeSet<MarginBox>,
    now_ms: i64,
    refresh_ms: Option<i64>,
    version: u64,
    hits: u64,
    misses: u64,
    unknowns: u64,
    refreshes: u64,
}

impl MarginCache {
    pub(crate) fn set_clock(&mut self, now_ms: i64, refresh_seconds: u32) {
        self.now_ms = now_ms;
        self.refresh_ms = (refresh_seconds > 0).then(|| i64::from(refresh_seconds) * 1_000);
    }

    fn hint(&mut self, key: MarginKey) -> bool {
        let boxed = key.margin_box();
        if self.asked.contains(&boxed) {
            return false;
        }
        if self.hints.len() >= MAX_PENDING_HINTS && !self.hints.contains_key(&boxed) {
            return false;
        }
        self.hints.insert(boxed, key);
        true
    }

    fn due(&self, estimate: &Estimate) -> bool {
        self.refresh_ms
            .is_some_and(|every| self.now_ms.saturating_sub(estimate.at_ms()) >= every)
    }

    pub(crate) fn lookup(&mut self, key: MarginKey) -> Lookup {
        let Some(estimate) = self.entries.get(&key.margin_box()).cloned() else {
            self.misses += 1;
            self.hint(key);
            return Lookup::Pending;
        };
        if self.due(&estimate) && self.hint(key) {
            self.refreshes += 1;
        }
        match estimate {
            Estimate::Known { required, .. } => {
                self.hits += 1;
                Lookup::Known(required)
            }
            Estimate::Unknown { .. } => {
                self.unknowns += 1;
                Lookup::Unknown
            }
        }
    }

    pub(crate) fn record(&mut self, key: MarginKey, estimate: Estimate) {
        let boxed = key.margin_box();
        self.hints.remove(&boxed);
        self.asked.remove(&boxed);
        self.entries.insert(boxed, estimate);
        self.version += 1;
    }

    pub(crate) fn invalidate_universe(&mut self, universe_version: u64) {
        self.entries
            .retain(|boxed, _| boxed.universe_version == universe_version);
        self.hints
            .retain(|boxed, _| boxed.universe_version == universe_version);
        self.asked
            .retain(|boxed| boxed.universe_version == universe_version);
        self.version += 1;
    }

    pub(crate) fn take_hints(&mut self) -> Vec<MarginKey> {
        let taken: Vec<MarginKey> = std::mem::take(&mut self.hints).into_values().collect();
        self.asked.extend(taken.iter().map(MarginKey::margin_box));
        taken
    }

    pub(crate) fn unsent(&mut self, keys: &[MarginKey]) {
        for key in keys {
            self.asked.remove(&key.margin_box());
        }
    }

    pub(crate) fn stats(&self) -> CacheStats {
        CacheStats {
            known: self
                .entries
                .values()
                .filter(|estimate| matches!(estimate, Estimate::Known { .. }))
                .count(),
            unknown: self
                .entries
                .values()
                .filter(|estimate| matches!(estimate, Estimate::Unknown { .. }))
                .count(),
            pending_hints: self.hints.len(),
            hits: self.hits,
            misses: self.misses,
            unknowns: self.unknowns,
            refreshes: self.refreshes,
            version: self.version,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct CacheStats {
    pub(crate) known: usize,
    pub(crate) unknown: usize,
    pub(crate) pending_hints: usize,
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) unknowns: u64,
    pub(crate) refreshes: u64,
    pub(crate) version: u64,
}

#[cfg(test)]
#[path = "../../tests/margin/cache.rs"]
mod tests;
