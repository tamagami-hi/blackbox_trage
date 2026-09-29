use serde::{Deserialize, Serialize};

use crate::common::money::{Money, Price, Quantity};
use crate::dhan::feed_packets::{DEPTH_LEVELS, Depth, DepthLevel, DepthSide};

const PERCENT_WHOLE: u32 = 100;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Side {
    Buy,
    Sell,
}

impl Side {
    pub(crate) const fn reversed(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Buy => "BUY",
            Self::Sell => "SELL",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Fill {
    pub(crate) price: Price,
    pub(crate) quantity: Quantity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SideSummary {
    pub(crate) side: Side,
    pub(crate) turnover: Money,
    pub(crate) worst_price: Price,
    pub(crate) allocations: [Option<Fill>; DEPTH_LEVELS],
}

impl SideSummary {
    pub(crate) fn limit_price(&self, tick_units: i64) -> Option<Price> {
        match self.side {
            Side::Buy => self.worst_price.round_up_to_tick(tick_units),
            Side::Sell => self.worst_price.round_down_to_tick(tick_units),
        }
    }

    pub(crate) fn levels_used(&self) -> usize {
        self.allocations.iter().flatten().count()
    }
}

pub(crate) fn walk(depth: &Depth, side: Side, quantity: Quantity) -> Option<SideSummary> {
    let mut allocations = [None; DEPTH_LEVELS];
    let mut turnover = Money::ZERO;
    let mut worst_price = None;
    let mut outstanding = quantity.units();

    for (level, entry) in depth.iter().enumerate() {
        if outstanding == 0 {
            break;
        }
        let resting = match side {
            Side::Buy => entry.ask,
            Side::Sell => entry.bid,
        };
        if !resting.is_available() {
            continue;
        }
        let price = Price::from_units(resting.price_units?)?;
        let taken = Quantity::from_units(resting.quantity.min(outstanding))?;
        turnover = turnover.add(Money::of(price, taken)?)?;
        allocations[level] = Some(Fill {
            price,
            quantity: taken,
        });
        worst_price = Some(price);
        outstanding -= taken.units();
    }

    if outstanding != 0 {
        return None;
    }

    Some(SideSummary {
        side,
        turnover,
        worst_price: worst_price?,
        allocations,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Walked {
    pub(crate) side: Side,
    pub(crate) turnover: Money,
    pub(crate) worst_price: Price,
}

impl Walked {
    pub(crate) fn limit_price(&self, tick_units: i64) -> Option<Price> {
        match self.side {
            Side::Buy => self.worst_price.round_up_to_tick(tick_units),
            Side::Sell => self.worst_price.round_down_to_tick(tick_units),
        }
    }
}

pub(crate) fn walk_resting(
    resting: &[DepthSide],
    side: Side,
    quantity: Quantity,
) -> Option<Walked> {
    let mut turnover = Money::ZERO;
    let mut worst_price = None;
    let mut outstanding = quantity.units();
    for level in resting {
        if outstanding == 0 {
            break;
        }
        if !level.is_available() {
            continue;
        }
        let price = Price::from_units(level.price_units?)?;
        let taken = Quantity::from_units(level.quantity.min(outstanding))?;
        turnover = turnover.add(Money::of(price, taken)?)?;
        worst_price = Some(price);
        outstanding -= taken.units();
    }
    if outstanding != 0 {
        return None;
    }
    Some(Walked {
        side,
        turnover,
        worst_price: worst_price?,
    })
}

fn shrunk(quantity: u32, pad_percent: u32) -> u32 {
    let keep = u64::from(PERCENT_WHOLE.saturating_sub(pad_percent));
    u32::try_from(u64::from(quantity) * keep / u64::from(PERCENT_WHOLE)).unwrap_or(0)
}

pub(crate) fn padded(depth: &Depth, pad_percent: u32) -> Depth {
    depth.map(|level| DepthLevel {
        bid: DepthSide {
            quantity: shrunk(level.bid.quantity, pad_percent),
            ..level.bid
        },
        ask: DepthSide {
            quantity: shrunk(level.ask.quantity, pad_percent),
            ..level.ask
        },
    })
}

pub(crate) fn thinned<const LEVELS: usize>(
    resting: &[DepthSide; LEVELS],
    pad_percent: u32,
) -> [DepthSide; LEVELS] {
    resting.map(|level| DepthSide {
        quantity: shrunk(level.quantity, pad_percent),
        ..level
    })
}

pub(crate) fn touch(depth: &Depth, side: Side, quantity: Quantity) -> Option<SideSummary> {
    let (level, resting) = depth
        .iter()
        .map(|entry| match side {
            Side::Buy => entry.ask,
            Side::Sell => entry.bid,
        })
        .enumerate()
        .find(|(_, resting)| resting.is_available())?;
    let price = Price::from_units(resting.price_units?)?;
    let mut allocations = [None; DEPTH_LEVELS];
    allocations[level] = Some(Fill { price, quantity });

    Some(SideSummary {
        side,
        turnover: Money::of(price, quantity)?,
        worst_price: price,
        allocations,
    })
}

#[cfg(test)]
#[path = "../../tests/common/depth.rs"]
mod tests;
