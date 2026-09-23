use crate::control::profiles::{MarginSettings, MarginSource};
use crate::strategy::money::Money;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Ledger {
    pub(crate) realised_gains: Money,
    pub(crate) realised_losses: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Budget {
    pub(crate) base: Money,
    pub(crate) effective: Money,
    pub(crate) source: MarginSource,
    pub(crate) account_available: Option<Money>,
}

impl Budget {
    pub(crate) fn authoritative(&self) -> Option<Money> {
        match self.source {
            MarginSource::EnteredBudget => Some(self.effective),
            MarginSource::AccountMargin => self.account_available,
        }
    }
}

pub(crate) fn effective(
    settings: &MarginSettings,
    ledger: Ledger,
    account_available: Option<Money>,
) -> Budget {
    let base = Money::from_paise(settings.entered_budget_paise);
    let gains = if settings.increase_with_realised_profit {
        ledger.realised_gains
    } else {
        Money::ZERO
    };
    let losses = if settings.decrease_with_realised_loss {
        ledger.realised_losses
    } else {
        Money::ZERO
    };

    let adjusted = base
        .add(gains)
        .and_then(|raised| raised.sub(losses))
        .unwrap_or(base);
    Budget {
        base,
        effective: if adjusted.units() < 0 {
            Money::ZERO
        } else {
            adjusted
        },
        source: settings.authoritative_source,
        account_available,
    }
}

#[cfg(test)]
#[path = "../../tests/margin/budget.rs"]
mod tests;
