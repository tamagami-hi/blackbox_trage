use std::collections::BTreeSet;
use std::sync::Arc;

use crate::box_arbitrage::execution::orders::{RetryBasis, RetryCheck, RetryOrder};
use crate::box_arbitrage::execution::rewind::{PricedOn, RewindReason};
use crate::box_arbitrage::execution::share::{UnconfirmedBox, at_or_below};
use crate::box_arbitrage::margin::poll::QuotedLegs;
use crate::box_arbitrage::margin::retry::finishing_at;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::dhan::feed_packets::Depth;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Settling {
    Verify(Arc<str>),
    Rewind(Arc<str>, RewindReason),
    Retry(Box<RetryOrder>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Shares {
    pub(crate) retry_percent: u32,
    pub(crate) poll_percent: u32,
    pub(crate) rewind_percent: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Unconfirmed {
    below_poll: BTreeSet<Arc<str>>,
    rewound: BTreeSet<Arc<str>>,
    retried: BTreeSet<(Arc<str>, u32, Option<i64>)>,
}

impl Unconfirmed {
    pub(crate) fn assess(
        &mut self,
        quoted: &QuotedLegs,
        boxes: &[UnconfirmedBox],
        shares: Shares,
        now_ms: i64,
    ) -> Vec<Settling> {
        let known = |intent: &Arc<str>| boxes.iter().any(|held| &held.intent == intent);
        self.below_poll.retain(known);
        self.rewound.retain(known);
        self.retried.retain(|(intent, _, _)| known(intent));
        let mut settling = Vec::new();
        for held in boxes {
            if held.rewinding || self.rewound.contains(&held.intent) {
                continue;
            }
            let depths = quoted_since(quoted, held);
            if let Some(depths) = &depths
                && let Some(loss) =
                    held.loss_over_limit(touches(depths, held.sides.map(Side::reversed)))
                && !finishable(held, depths, shares)
            {
                self.rewound.insert(Arc::clone(&held.intent));
                settling.push(Settling::Rewind(
                    Arc::clone(&held.intent),
                    RewindReason::FailSafe {
                        loss,
                        expected_net: held.expected_net,
                        on: PricedOn::Quote,
                    },
                ));
                continue;
            }
            if held.awaiting_retry {
                let pause = held.retry_paused_until_ms;
                if pause.is_some_and(|until_ms| now_ms < until_ms) {
                    continue;
                }
                if self
                    .retried
                    .insert((Arc::clone(&held.intent), held.retries, pause))
                {
                    settling.push(requote(held, shares));
                }
                continue;
            }
            let Some(net) = depths
                .as_ref()
                .and_then(|depths| held.live_net(touches(depths, held.sides)))
            else {
                continue;
            };
            if at_or_below(net, held.expected_net, shares.rewind_percent) == Some(true) {
                self.rewound.insert(Arc::clone(&held.intent));
                settling.push(Settling::Rewind(
                    Arc::clone(&held.intent),
                    RewindReason::RewindShare { net },
                ));
                continue;
            }
            match at_or_below(net, held.expected_net, shares.poll_percent) {
                Some(true) => {
                    if self.below_poll.insert(Arc::clone(&held.intent)) {
                        settling.push(Settling::Verify(Arc::clone(&held.intent)));
                    }
                }
                Some(false) => {
                    self.below_poll.remove(&held.intent);
                }
                None => {}
            }
        }
        settling
    }

    pub(crate) fn unsent(&mut self, settling: &Settling) {
        match settling {
            Settling::Verify(intent) => self.below_poll.remove(intent),
            Settling::Rewind(intent, _) => self.rewound.remove(intent),
            Settling::Retry(order) => self.retried.remove(&(
                Arc::clone(&order.intent),
                order.attempt.saturating_sub(1),
                order.check.held.retry_paused_until_ms,
            )),
        };
    }
}

fn requote(held: &UnconfirmedBox, shares: Shares) -> Settling {
    Settling::Retry(Box::new(RetryOrder {
        intent: Arc::clone(&held.intent),
        attempt: held.retries + 1,
        legs: [None; BOX_LEGS],
        check: RetryCheck {
            held: held.clone(),
            retry_percent: shares.retry_percent,
            floor_percent: shares.rewind_percent,
        },
        basis: RetryBasis::Asked,
    }))
}

fn quoted_since(quoted: &QuotedLegs, held: &UnconfirmedBox) -> Option<[Depth; BOX_LEGS]> {
    let mut depths = [Depth::default(); BOX_LEGS];
    for (at, id) in held.security_ids.iter().enumerate() {
        let leg = quoted
            .get(id)
            .filter(|leg| leg.at_ms >= held.opened_at_ms)?;
        depths[at] = leg.depth;
    }
    Some(depths)
}

fn finishable(held: &UnconfirmedBox, depths: &[Depth; BOX_LEGS], shares: Shares) -> bool {
    finishing_at(held, depths)
        .is_some_and(|(_, net)| held.clears_retry_floor(net, shares.retry_percent) == Some(true))
}

fn touches(depths: &[Depth; BOX_LEGS], sides: [Side; BOX_LEGS]) -> [Option<i64>; BOX_LEGS] {
    std::array::from_fn(|at| {
        let touch = depths[at][0];
        match sides[at] {
            Side::Buy => touch.ask.price_units,
            Side::Sell => touch.bid.price_units,
        }
    })
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/pending.rs"]
mod tests;
