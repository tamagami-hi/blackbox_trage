use std::sync::Arc;

use super::confirm::touch_price;
use crate::box_arbitrage::execution::orders::{Command, RetryBasis, RetryLeg, RetryOrder};
use crate::box_arbitrage::execution::rewind::{PricedOn, RewindReason};
use crate::box_arbitrage::execution::share::{UnconfirmedBox, holds};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::walk;
use crate::common::money::{Money, Quantity};
use crate::dhan::feed_packets::Depth;

type Finishing = ([Option<RetryLeg>; BOX_LEGS], Money);

pub(crate) fn confirm_retry(order: RetryOrder, quoted: &[Depth; BOX_LEGS]) -> Command {
    let rewind = |reason| Command::Rewind(Arc::clone(&order.intent), reason);
    let held = &order.check.held;
    let Some((legs, net)) = finishing_at(held, quoted) else {
        return rewind(RewindReason::Unpriced(PricedOn::Quote));
    };
    if held.clears_retry_floor(net, order.check.retry_percent) == Some(true) {
        return Command::Retry(Box::new(RetryOrder {
            legs,
            basis: RetryBasis::GateHolds { net },
            ..order
        }));
    }
    let exits = std::array::from_fn(|at| touch_price(&quoted[at], held.sides[at].reversed()));
    let loss = held.rewind_loss(exits);
    let unwinding = loss.and_then(Money::negated);
    if let Some(unwinding) = unwinding
        && holds(net, held.expected_net, order.check.floor_percent) == Some(true)
        && net >= unwinding
    {
        return Command::Retry(Box::new(RetryOrder {
            legs,
            basis: RetryBasis::Finishing { net, unwinding },
            ..order
        }));
    }
    match loss {
        Some(loss) if loss > held.expected_net => rewind(RewindReason::FailSafe {
            loss,
            expected_net: held.expected_net,
            on: PricedOn::Quote,
        }),
        _ => rewind(RewindReason::Disappeared {
            net,
            on: PricedOn::Quote,
        }),
    }
}

pub(crate) fn finishing_at(held: &UnconfirmedBox, quoted: &[Depth; BOX_LEGS]) -> Option<Finishing> {
    let mut legs = [None; BOX_LEGS];
    let mut walked: [Option<Money>; BOX_LEGS] = [None; BOX_LEGS];
    for at in 0..BOX_LEGS {
        let remaining = held.remaining_units(at);
        if remaining == 0 {
            continue;
        }
        let summary = walk(
            &quoted[at],
            held.sides[at],
            Quantity::from_units(remaining)?,
        )?;
        legs[at] = Some(RetryLeg {
            limit: summary.limit_price(held.tick_units)?,
            tick_units: held.tick_units,
            depth: quoted[at],
        });
        walked[at] = Some(summary.turnover);
    }
    Some((legs, held.retry_net(walked)?))
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/retry.rs"]
mod tests;
