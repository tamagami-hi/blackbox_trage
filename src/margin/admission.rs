use std::collections::BTreeMap;
use std::sync::Arc;

use super::budget::Budget;
use super::cache::{Lookup, MarginCache, MarginKey};
use crate::strategy::money::Money;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Blocked {
    MarginUnknown,
    MarginPending,
    NoAuthoritativeBudget,
    InsufficientHeadroom,
}

impl Blocked {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::MarginUnknown => "margin_unknown",
            Self::MarginPending => "margin_pending",
            Self::NoAuthoritativeBudget => "no_authoritative_budget",
            Self::InsufficientHeadroom => "insufficient_headroom",
        }
    }

    pub(crate) const fn stops_all_entries(self) -> bool {
        matches!(
            self,
            Self::InsufficientHeadroom | Self::NoAuthoritativeBudget
        )
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Reservations {
    committed: BTreeMap<Arc<str>, Money>,
}

impl Reservations {
    pub(crate) fn commit(&mut self, box_id: Arc<str>, required: Money) -> bool {
        if self.committed.contains_key(&box_id) {
            return false;
        }
        self.committed.insert(box_id, required);
        true
    }

    pub(crate) fn committed_total(&self) -> Money {
        self.committed
            .values()
            .try_fold(Money::ZERO, |total, amount| total.add(*amount))
            .unwrap_or(Money::ZERO)
    }

    pub(crate) fn len(&self) -> usize {
        self.committed.len()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Headroom {
    pub(crate) authoritative: Option<Money>,
    pub(crate) committed: Money,
}

impl Headroom {
    pub(crate) fn of(budget: &Budget, reservations: &Reservations) -> Self {
        Self {
            authoritative: budget.authoritative(),
            committed: reservations.committed_total(),
        }
    }

    pub(crate) fn remaining(&self) -> Option<Money> {
        self.authoritative?.sub(self.committed)
    }
}

pub(crate) fn admit(
    cache: &mut MarginCache,
    headroom: Headroom,
    key: MarginKey,
) -> Result<Money, Blocked> {
    let Some(remaining) = headroom.remaining() else {
        return Err(Blocked::NoAuthoritativeBudget);
    };
    match cache.lookup(key) {
        Lookup::Unknown => Err(Blocked::MarginUnknown),
        Lookup::Pending => Err(Blocked::MarginPending),
        Lookup::Known(required) => {
            if required > remaining {
                Err(Blocked::InsufficientHeadroom)
            } else {
                Ok(required)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/margin/admission.rs"]
mod tests;
