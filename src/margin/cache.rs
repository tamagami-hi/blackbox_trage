use std::collections::{BTreeSet, HashMap};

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

#[derive(Clone, Debug, Default)]
pub(crate) struct MarginCache {
    entries: HashMap<MarginKey, Estimate>,
    hints: BTreeSet<MarginKey>,
    version: u64,
    hits: u64,
    misses: u64,
    unknowns: u64,
}

impl MarginCache {
    pub(crate) fn lookup(&mut self, key: MarginKey) -> Lookup {
        match self.entries.get(&key) {
            Some(Estimate::Known { required, .. }) => {
                self.hits += 1;
                Lookup::Known(*required)
            }
            Some(Estimate::Unknown { .. }) => {
                self.unknowns += 1;
                Lookup::Unknown
            }
            None => {
                self.misses += 1;
                if self.hints.len() < MAX_PENDING_HINTS {
                    self.hints.insert(key);
                }
                Lookup::Pending
            }
        }
    }

    pub(crate) fn record(&mut self, key: MarginKey, estimate: Estimate) {
        self.hints.remove(&key);
        self.entries.insert(key, estimate);
        self.version += 1;
    }

    pub(crate) fn invalidate_universe(&mut self, universe_version: u64) {
        self.entries
            .retain(|key, _| key.universe_version == universe_version);
        self.hints
            .retain(|key| key.universe_version == universe_version);
        self.version += 1;
    }

    pub(crate) fn take_hints(&mut self) -> Vec<MarginKey> {
        std::mem::take(&mut self.hints).into_iter().collect()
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
    pub(crate) version: u64,
}

#[cfg(test)]
#[path = "../../tests/margin/cache.rs"]
mod tests;
