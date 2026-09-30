use std::collections::BTreeSet;
use std::sync::Arc;

use super::monitor::locate;
use crate::box_arbitrage::execution::orders::{RetryCheck, RetryLeg, RetryOrder};
use crate::box_arbitrage::execution::rewind::{PricedOn, RewindReason};
use crate::box_arbitrage::execution::share::{UnconfirmedBox, at_or_below};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::{Side, walk};
use crate::common::money::{Money, Quantity};
use crate::market_data::snapshot::EvaluationSnapshot;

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
        snapshot: &EvaluationSnapshot,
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
            let legs = locate(snapshot, held.security_ids);
            if let Some(loss) =
                legs.and_then(|legs| held.loss_over_limit(exits(snapshot, legs, held)))
            {
                self.rewound.insert(Arc::clone(&held.intent));
                settling.push(Settling::Rewind(
                    Arc::clone(&held.intent),
                    RewindReason::FailSafe {
                        loss,
                        expected_net: held.expected_net,
                        on: PricedOn::Feed,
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
                    settling.push(retry_or_rewind(snapshot, held, shares.retry_percent));
                }
                continue;
            }
            let Some(net) =
                legs.and_then(|legs| held.live_net(touches(snapshot, legs, held.sides)))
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

fn retry_or_rewind(
    snapshot: &EvaluationSnapshot,
    held: &UnconfirmedBox,
    retry_percent: u32,
) -> Settling {
    let rewind = |reason| Settling::Rewind(Arc::clone(&held.intent), reason);
    let unpriced = rewind(RewindReason::Unpriced(PricedOn::Feed));
    let Some(legs) = locate(snapshot, held.security_ids) else {
        return unpriced;
    };
    let mut fresh: [Option<RetryLeg>; BOX_LEGS] = [None; BOX_LEGS];
    let mut walked: [Option<Money>; BOX_LEGS] = [None; BOX_LEGS];
    for (at, contract_at) in legs.into_iter().enumerate() {
        let Some(rest) = Quantity::from_units(held.remaining_units(at)) else {
            continue;
        };
        let priced = snapshot
            .contract(contract_at)
            .filter(|contract| contract.book_live)
            .and_then(|contract| {
                let summary = walk(&contract.depth, held.sides[at], rest)?;
                let tick_units = contract.terms.tick_size_units;
                Some((
                    RetryLeg {
                        limit: summary.limit_price(tick_units)?,
                        tick_units,
                        depth: contract.depth,
                    },
                    summary.turnover,
                ))
            });
        let Some((leg, turnover)) = priced else {
            return unpriced;
        };
        fresh[at] = Some(leg);
        walked[at] = Some(turnover);
    }
    let Some(net) = held.retry_net(walked) else {
        return unpriced;
    };
    match held.clears_retry_floor(net, retry_percent) {
        Some(true) => Settling::Retry(Box::new(RetryOrder {
            intent: Arc::clone(&held.intent),
            attempt: held.retries + 1,
            legs: fresh,
            check: RetryCheck {
                held: held.clone(),
                retry_percent,
            },
        })),
        Some(false) | None => rewind(RewindReason::Disappeared {
            net,
            on: PricedOn::Feed,
        }),
    }
}

fn touches(
    snapshot: &EvaluationSnapshot,
    legs: [usize; BOX_LEGS],
    sides: [Side; BOX_LEGS],
) -> [Option<i64>; BOX_LEGS] {
    std::array::from_fn(|at| {
        let contract = snapshot
            .contract(legs[at])
            .filter(|found| found.book_live)?;
        let touch = contract.depth[0];
        match sides[at] {
            Side::Buy => touch.ask.price_units,
            Side::Sell => touch.bid.price_units,
        }
    })
}

fn exits(
    snapshot: &EvaluationSnapshot,
    legs: [usize; BOX_LEGS],
    held: &UnconfirmedBox,
) -> [Option<i64>; BOX_LEGS] {
    touches(snapshot, legs, held.sides.map(Side::reversed))
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/pending.rs"]
mod tests;
