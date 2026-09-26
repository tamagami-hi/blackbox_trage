use super::box_math::{EntryBudgets, ExitPolicy};
use crate::common::money::{Money, Quantity};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PerUnit {
    pub(crate) entry_gate: Money,
    pub(crate) safety_buffer: Money,
    pub(crate) entry_slippage: Money,
    pub(crate) exit_slippage: Money,
    pub(crate) minimum_exit_net: Money,
}

pub(crate) fn resolved(flat: Money, per_unit: Money, quantity: Quantity) -> Option<Money> {
    if !per_unit.is_positive() {
        return Some(flat);
    }
    let scaled = per_unit.units().checked_mul(i128::from(quantity.units()))?;
    Some(flat.larger_of(Money::from_units(scaled)))
}

impl PerUnit {
    pub(crate) fn budgets(&self, flat: &EntryBudgets, quantity: Quantity) -> Option<EntryBudgets> {
        Some(EntryBudgets {
            entry_gate: resolved(flat.entry_gate, self.entry_gate, quantity)?,
            safety_buffer: resolved(flat.safety_buffer, self.safety_buffer, quantity)?,
            entry_slippage: resolved(flat.entry_slippage, self.entry_slippage, quantity)?,
            exit_slippage: resolved(flat.exit_slippage, self.exit_slippage, quantity)?,
        })
    }

    pub(crate) fn exit(&self, flat: &ExitPolicy, quantity: Quantity) -> Option<ExitPolicy> {
        Some(ExitPolicy {
            exit_slippage: resolved(flat.exit_slippage, self.exit_slippage, quantity)?,
            minimum_exit_net: resolved(flat.minimum_exit_net, self.minimum_exit_net, quantity)?,
            ..*flat
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/thresholds.rs"]
mod tests;
