use super::admission::{Blocked, Headroom, MarginRead, admit};
use super::table::box_key;
use crate::box_arbitrage::strategy::box_math::Direction;
use crate::box_arbitrage::strategy::selector::ScanWindow;
use crate::common::money::Money;
use crate::control::profiles::ProductKind;
use crate::market_data::snapshot::UnderlyingQuote;

type Verdict = (i64, i64, Direction, Result<Money, Blocked>);

#[derive(Debug, Default)]
pub(crate) struct WindowGate {
    verdicts: Vec<Verdict>,
}

impl WindowGate {
    pub(crate) fn of(
        window: &ScanWindow,
        underlying: &UnderlyingQuote,
        margin: &MarginRead,
        headroom: &Headroom,
        directions: &[Direction],
        product: ProductKind,
        quantity_units: u32,
    ) -> Self {
        let mut verdicts = Vec::with_capacity(window.pairs.len() * directions.len());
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
                verdicts.push((
                    low.strike_units,
                    high.strike_units,
                    *direction,
                    admit(margin, headroom, &key, quantity_units),
                ));
            }
        }
        Self { verdicts }
    }

    pub(crate) fn verdict(
        &self,
        lower_strike_units: i64,
        upper_strike_units: i64,
        direction: Direction,
    ) -> Result<Money, Blocked> {
        self.verdicts
            .iter()
            .find(|(lower, upper, way, _)| {
                *lower == lower_strike_units && *upper == upper_strike_units && *way == direction
            })
            .map_or(Err(Blocked::MarginUnknown), |(_, _, _, verdict)| *verdict)
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/filter.rs"]
mod tests;
