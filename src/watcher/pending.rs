use std::collections::BTreeSet;
use std::sync::Arc;

use super::monitor::locate;
use crate::execution::share::{UnconfirmedBox, at_or_below};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::box_math::BOX_LEGS;
use crate::strategy::depth::Side;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Settling {
    Verify(Arc<str>),
    Rewind(Arc<str>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Shares {
    pub(crate) poll_percent: u32,
    pub(crate) rewind_percent: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Unconfirmed {
    below_poll: BTreeSet<Arc<str>>,
    rewound: BTreeSet<Arc<str>>,
}

impl Unconfirmed {
    pub(crate) fn assess(
        &mut self,
        snapshot: &EvaluationSnapshot,
        boxes: &[UnconfirmedBox],
        shares: Shares,
    ) -> Vec<Settling> {
        let known = |intent: &Arc<str>| boxes.iter().any(|held| &held.intent == intent);
        self.below_poll.retain(known);
        self.rewound.retain(known);
        let mut settling = Vec::new();
        for held in boxes {
            if held.rewinding || self.rewound.contains(&held.intent) {
                continue;
            }
            let Some(net) = locate(snapshot, held.security_ids)
                .and_then(|legs| held.live_net(touches(snapshot, legs, held.sides)))
            else {
                continue;
            };
            if at_or_below(net, held.expected_net, shares.rewind_percent) == Some(true) {
                self.rewound.insert(Arc::clone(&held.intent));
                settling.push(Settling::Rewind(Arc::clone(&held.intent)));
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
            Settling::Rewind(intent) => self.rewound.remove(intent),
        };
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

#[cfg(test)]
#[path = "../../tests/watcher/pending.rs"]
mod tests;
