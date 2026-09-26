use std::collections::BTreeSet;

use super::records::LegIntent;
use crate::common::money::{Money, Price, Quantity};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LegStatus {
    Planned,
    Dispatched,
    Acknowledged,
    PartiallyFilled,
    Filled,
    Rejected,
    Cancelled,
}

impl LegStatus {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Dispatched => "dispatched",
            Self::Acknowledged => "acknowledged",
            Self::PartiallyFilled => "partially_filled",
            Self::Filled => "filled",
            Self::Rejected => "rejected",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LegFault {
    Overfilled { requested: u32, attempted: u32 },
    Contradiction(&'static str),
    Overflow,
}

#[derive(Clone, Debug)]
pub(crate) struct LegRecord {
    pub(crate) intent: LegIntent,
    pub(crate) correlation: Option<String>,
    pub(crate) broker_ref: Option<String>,
    pub(crate) dispatched_at_ms: Option<i64>,
    pub(crate) acknowledged_at_ms: Option<i64>,
    pub(crate) filled_units: u32,
    pub(crate) turnover: Money,
    pub(crate) fills: BTreeSet<String>,
    pub(crate) rejection: Option<String>,
    pub(crate) cancelled: bool,
    pub(crate) retries: u32,
}

impl LegRecord {
    pub(crate) fn planned(intent: LegIntent) -> Self {
        Self {
            intent,
            correlation: None,
            broker_ref: None,
            dispatched_at_ms: None,
            acknowledged_at_ms: None,
            filled_units: 0,
            turnover: Money::ZERO,
            fills: BTreeSet::new(),
            rejection: None,
            cancelled: false,
            retries: 0,
        }
    }

    pub(crate) fn status(&self) -> LegStatus {
        if self.filled_units >= self.intent.quantity_units {
            return LegStatus::Filled;
        }
        if self.rejection.is_some() {
            return LegStatus::Rejected;
        }
        if self.cancelled {
            return LegStatus::Cancelled;
        }
        if self.filled_units > 0 {
            return LegStatus::PartiallyFilled;
        }
        if self.acknowledged_at_ms.is_some() {
            return LegStatus::Acknowledged;
        }
        if self.dispatched_at_ms.is_some() {
            return LegStatus::Dispatched;
        }
        LegStatus::Planned
    }

    pub(crate) const fn ended(&self) -> bool {
        self.rejection.is_some() || self.cancelled
    }

    pub(crate) const fn working(&self) -> bool {
        self.dispatched_at_ms.is_some()
            && !self.is_filled()
            && self.rejection.is_none()
            && !self.cancelled
    }

    pub(crate) const fn remaining_units(&self) -> u32 {
        self.intent.quantity_units.saturating_sub(self.filled_units)
    }

    pub(crate) const fn is_filled(&self) -> bool {
        self.filled_units >= self.intent.quantity_units
    }

    pub(crate) fn dispatch(&mut self, at_ms: i64, correlation: &str) -> Result<bool, LegFault> {
        match &self.correlation {
            Some(existing) if existing == correlation => Ok(false),
            Some(_) if self.ended() && !self.is_filled() => {
                self.correlation = Some(correlation.to_owned());
                self.broker_ref = None;
                self.acknowledged_at_ms = None;
                self.rejection = None;
                self.cancelled = false;
                self.retries += 1;
                Ok(false)
            }
            Some(_) => Err(LegFault::Contradiction(
                "the leg was dispatched under a different correlation id while its order \
                 still worked",
            )),
            None => {
                self.correlation = Some(correlation.to_owned());
                self.dispatched_at_ms = Some(at_ms);
                Ok(true)
            }
        }
    }

    pub(crate) fn acknowledge(&mut self, at_ms: i64, broker_ref: &str) -> Result<(), LegFault> {
        if self.dispatched_at_ms.is_none() {
            return Err(LegFault::Contradiction(
                "the leg was acknowledged before it was dispatched",
            ));
        }
        match &self.broker_ref {
            Some(existing) if existing == broker_ref => Ok(()),
            Some(_) => Err(LegFault::Contradiction(
                "the leg was acknowledged under a different broker reference",
            )),
            None => {
                self.broker_ref = Some(broker_ref.to_owned());
                self.acknowledged_at_ms = Some(at_ms);
                Ok(())
            }
        }
    }

    pub(crate) fn fill(
        &mut self,
        fill_id: &str,
        price_units: i64,
        quantity_units: u32,
    ) -> Result<bool, LegFault> {
        if self.fills.contains(fill_id) {
            return Ok(false);
        }
        if self.dispatched_at_ms.is_none() {
            return Err(LegFault::Contradiction(
                "the leg filled before it was dispatched",
            ));
        }
        let attempted = self
            .filled_units
            .checked_add(quantity_units)
            .ok_or(LegFault::Overflow)?;
        if attempted > self.intent.quantity_units {
            return Err(LegFault::Overfilled {
                requested: self.intent.quantity_units,
                attempted,
            });
        }
        let price = Price::from_units(price_units).ok_or(LegFault::Overflow)?;
        let quantity = Quantity::from_units(quantity_units).ok_or(LegFault::Overflow)?;
        let value = Money::of(price, quantity).ok_or(LegFault::Overflow)?;
        self.turnover = self.turnover.add(value).ok_or(LegFault::Overflow)?;
        self.filled_units = attempted;
        self.fills.insert(fill_id.to_owned());
        Ok(true)
    }

    pub(crate) fn reject(&mut self, detail: &str) -> Result<(), LegFault> {
        match &self.rejection {
            Some(existing) if existing == detail => Ok(()),
            Some(_) => Err(LegFault::Contradiction(
                "the leg was rejected twice for different reasons",
            )),
            None => {
                self.rejection = Some(detail.to_owned());
                Ok(())
            }
        }
    }

    pub(crate) const fn cancel(&mut self) {
        self.cancelled = true;
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/legs.rs"]
mod tests;
