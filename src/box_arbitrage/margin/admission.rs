use std::collections::BTreeMap;
use std::sync::Arc;

use super::budget::Budget;
use super::table::{BoxKey, Lookup, MarginTable, required};
use crate::box_arbitrage::execution::orders::MarginHeld;
use crate::common::money::Money;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Blocked {
    MarginUnknown,
    MarginPending,
    NoAuthoritativeBudget,
    InsufficientHeadroom,
    ExactAboveHeadroom,
}

impl Blocked {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::MarginUnknown => "margin_unknown",
            Self::MarginPending => "margin_pending",
            Self::NoAuthoritativeBudget => "no_authoritative_budget",
            Self::InsufficientHeadroom => "insufficient_headroom",
            Self::ExactAboveHeadroom => "exact_above_headroom",
        }
    }

    pub(crate) const fn stops_all_entries(self) -> bool {
        matches!(self, Self::NoAuthoritativeBudget)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Reservations {
    committed: BTreeMap<Arc<str>, Money>,
}

impl Reservations {
    pub(crate) fn reserve(&mut self, intent: &str, amount: Money) {
        self.committed.insert(Arc::from(intent), amount);
    }

    pub(crate) fn committed_total(&self) -> Option<Money> {
        self.committed
            .values()
            .try_fold(Money::ZERO, |total, amount| total.add(*amount))
    }

    pub(crate) fn len(&self) -> usize {
        self.committed.len()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Headroom {
    authoritative: Option<Money>,
    committed: Option<Money>,
    in_flight: Option<Money>,
    reserved_this_pass: Money,
}

impl Headroom {
    pub(crate) fn of(budget: &Budget, committed: &Reservations) -> Self {
        Self {
            authoritative: budget.authoritative(),
            committed: committed.committed_total(),
            in_flight: Some(Money::ZERO),
            reserved_this_pass: Money::ZERO,
        }
    }

    pub(crate) const fn less_in_flight(self, in_flight: Option<Money>) -> Self {
        Self { in_flight, ..self }
    }

    pub(crate) fn remaining(&self) -> Option<Money> {
        self.authoritative?
            .sub(self.committed?)?
            .sub(self.in_flight?)?
            .sub(self.reserved_this_pass)
    }

    pub(crate) fn reserve_for_proposal(&mut self, required: Money) -> bool {
        match self.reserved_this_pass.add(required) {
            Some(reserved) => {
                self.reserved_this_pass = reserved;
                true
            }
            None => false,
        }
    }

    pub(crate) const fn reserved_this_pass(&self) -> Money {
        self.reserved_this_pass
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MarginRead<'table> {
    pub(crate) table: &'table MarginTable,
    pub(crate) now_ms: i64,
    pub(crate) stale_ms: Option<i64>,
    pub(crate) lots: u32,
    pub(crate) pad_percent: Option<u32>,
    pub(crate) held: &'table [MarginHeld],
    pub(crate) hold_ms: Option<i64>,
}

impl MarginRead<'_> {
    fn held_exact(&self, key: &BoxKey, quantity_units: u32) -> Option<Money> {
        self.held
            .iter()
            .filter(|held| held.names(key, quantity_units))
            .filter(|held| held.fresh(self.now_ms, self.hold_ms))
            .map(|held| held.exact)
            .max()
    }
}

pub(crate) fn admit(
    margin: &MarginRead,
    headroom: &Headroom,
    key: &BoxKey,
    quantity_units: u32,
) -> Result<Money, Blocked> {
    let Some(remaining) = headroom.remaining() else {
        return Err(Blocked::NoAuthoritativeBudget);
    };
    let Some(pad_percent) = margin.pad_percent else {
        return Err(Blocked::MarginUnknown);
    };
    let held = margin.held_exact(key, quantity_units);
    if let Some(exact) = held
        && exact > remaining
    {
        return Err(Blocked::ExactAboveHeadroom);
    }
    match margin.table.lookup(key, margin.now_ms, margin.stale_ms) {
        Lookup::Unknown => Err(Blocked::MarginUnknown),
        Lookup::Pending => Err(Blocked::MarginPending),
        Lookup::Known(per_lot) => {
            let Some(estimate) = required(per_lot, margin.lots, pad_percent) else {
                return Err(Blocked::MarginUnknown);
            };
            let needed = held.map_or(estimate, |exact| estimate.max(exact));
            if needed > remaining {
                Err(Blocked::InsufficientHeadroom)
            } else {
                Ok(needed)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/admission.rs"]
mod tests;
