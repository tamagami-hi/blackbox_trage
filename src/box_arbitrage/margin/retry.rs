use std::sync::Arc;

use super::confirm::touch_price;
use crate::box_arbitrage::execution::orders::{Command, RetryLeg, RetryOrder};
use crate::box_arbitrage::execution::rewind::{PricedOn, RewindReason};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::walk;
use crate::common::money::{Money, Quantity};
use crate::dhan::feed_packets::Depth;

pub(crate) fn confirm_retry(order: RetryOrder, quoted: &[Depth; BOX_LEGS]) -> Command {
    let rewind = |reason| Command::Rewind(Arc::clone(&order.intent), reason);
    let held = &order.check.held;
    let exits = std::array::from_fn(|at| touch_price(&quoted[at], held.sides[at].reversed()));
    if let Some(loss) = held.loss_over_limit(exits) {
        return rewind(RewindReason::FailSafe {
            loss,
            expected_net: held.expected_net,
            on: PricedOn::Quote,
        });
    }
    let unpriced = rewind(RewindReason::Unpriced(PricedOn::Quote));
    let mut legs = order.legs;
    let mut walked: [Option<Money>; BOX_LEGS] = [None; BOX_LEGS];
    for at in 0..BOX_LEGS {
        let remaining = held.remaining_units(at);
        if remaining == 0 {
            continue;
        }
        let Some(leg) = order.legs[at] else {
            return unpriced;
        };
        let priced = Quantity::from_units(remaining)
            .and_then(|quantity| walk(&quoted[at], held.sides[at], quantity))
            .and_then(|summary| Some((summary.limit_price(leg.tick_units)?, summary.turnover)));
        let Some((limit, turnover)) = priced else {
            return unpriced;
        };
        legs[at] = Some(RetryLeg {
            limit,
            depth: quoted[at],
            ..leg
        });
        walked[at] = Some(turnover);
    }
    let Some(net) = held.retry_net(walked) else {
        return unpriced;
    };
    match held.clears_retry_floor(net, order.check.retry_percent) {
        Some(true) => Command::Retry(Box::new(RetryOrder { legs, ..order })),
        Some(false) | None => rewind(RewindReason::Disappeared {
            net,
            on: PricedOn::Quote,
        }),
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/retry.rs"]
mod tests;
