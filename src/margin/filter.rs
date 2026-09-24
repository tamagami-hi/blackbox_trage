use super::admission::{Blocked, Headroom, MarginRead, admit};
use super::table::{width_in_steps, width_key};
use crate::control::profiles::ProductKind;
use crate::market_data::snapshot::UnderlyingQuote;
use crate::strategy::box_math::Direction;
use crate::strategy::money::Money;
use crate::strategy::selector::ScanWindow;

#[derive(Debug, Default)]
pub(crate) struct WindowGate {
    verdicts: Vec<(usize, Direction, Result<Money, Blocked>)>,
}

impl WindowGate {
    pub(crate) fn of(
        window: &ScanWindow,
        underlying: &UnderlyingQuote,
        margin: &MarginRead,
        headroom: &Headroom,
        directions: &[Direction],
        product: ProductKind,
    ) -> Self {
        let mut verdicts = Vec::new();
        for &(lower, upper) in &window.pairs {
            let (Some(low), Some(high)) = (window.strikes.get(lower), window.strikes.get(upper))
            else {
                continue;
            };
            let Some(width) = width_in_steps(
                low.strike_units,
                high.strike_units,
                underlying.strike_step_units,
            ) else {
                continue;
            };
            for direction in directions {
                if verdicts
                    .iter()
                    .any(|(seen, way, _)| *seen == width && way == direction)
                {
                    continue;
                }
                let key = width_key(
                    &underlying.symbol,
                    &underlying.expiry,
                    width,
                    *direction,
                    product,
                );
                verdicts.push((width, *direction, admit(margin, headroom, &key)));
            }
        }
        Self { verdicts }
    }

    pub(crate) fn verdict(
        &self,
        width: Option<usize>,
        direction: Direction,
    ) -> Result<Money, Blocked> {
        let Some(width) = width else {
            return Err(Blocked::MarginUnknown);
        };
        self.verdicts
            .iter()
            .find(|(seen, way, _)| *seen == width && *way == direction)
            .map_or(Err(Blocked::MarginUnknown), |(_, _, verdict)| *verdict)
    }
}

#[cfg(test)]
#[path = "../../tests/margin/filter.rs"]
mod tests;
