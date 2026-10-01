use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::margin::funds::FundState;
use crate::common::money::Money;
use crate::control::profiles::{MarginSettings, MarginSource};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Ledger {
    pub(crate) realised_gains: Money,
    pub(crate) realised_losses: Money,
}

impl Ledger {
    pub(crate) fn with(self, realised: Money) -> Option<Self> {
        if realised.is_positive() {
            Some(Self {
                realised_gains: self.realised_gains.add(realised)?,
                ..self
            })
        } else {
            Some(Self {
                realised_losses: self.realised_losses.add(realised.magnitude()?)?,
                ..self
            })
        }
    }

    pub(crate) fn plus(self, other: Self) -> Option<Self> {
        Some(Self {
            realised_gains: self.realised_gains.add(other.realised_gains)?,
            realised_losses: self.realised_losses.add(other.realised_losses)?,
        })
    }

    pub(crate) fn of_since(log: &[(i64, Money)], since_ms: i64) -> Option<Self> {
        log.iter()
            .filter(|(at_ms, _)| *at_ms >= since_ms)
            .try_fold(Self::default(), |ledger, (_, realised)| {
                ledger.with(*realised)
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Budget {
    pub(crate) base: Money,
    pub(crate) effective: Money,
    pub(crate) source: MarginSource,
    pub(crate) account_available: Option<Money>,
    pub(crate) ledger_known: bool,
}

impl Budget {
    pub(crate) fn authoritative(&self) -> Option<Money> {
        match self.source {
            MarginSource::EnteredBudget => {
                let entered = self.ledger_known.then_some(self.effective)?;
                Some(
                    self.account_available
                        .map_or(entered, |broker| entered.min(broker)),
                )
            }
            MarginSource::AccountMargin => self.account_available,
        }
    }

    pub(crate) const fn without_known_ledger(self) -> Self {
        Self {
            ledger_known: false,
            ..self
        }
    }
}

pub(crate) fn account_figure(
    source: MarginSource,
    mode: Mode,
    funds: &FundState,
    today: Option<Ledger>,
) -> Option<Money> {
    match (source, mode) {
        (MarginSource::AccountMargin, Mode::Paper) => {
            let today = today?;
            funds
                .broker_available()?
                .add(today.realised_gains)?
                .sub(today.realised_losses)
        }
        _ => funds.account_available(mode),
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
        ledger_known: true,
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/budget.rs"]
mod tests;
