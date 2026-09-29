use std::collections::BTreeSet;

use super::depth_packets::DEEP_PER_CONNECTION;
use super::instruments::subscription::Subscription;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::dhan::instruments::segments::ExchangeSegment;

pub(crate) const MAX_DEPTH_CONNECTIONS: usize = 3;

pub(crate) type Slots = Vec<BTreeSet<Subscription>>;

pub(crate) fn open_legs(exposure: &Exposure) -> Vec<Subscription> {
    exposure
        .positions
        .iter()
        .map(|held| held.security_ids)
        .chain(
            exposure
                .residual
                .iter()
                .map(|residual| residual.security_ids),
        )
        .flatten()
        .map(|security_id| Subscription {
            segment: ExchangeSegment::NseFno,
            security_id: security_id.to_string(),
        })
        .collect()
}

pub(crate) fn plan_slots(
    held: &[BTreeSet<Subscription>],
    wanted: &[Subscription],
    limit: usize,
) -> Slots {
    let limit = limit.min(MAX_DEPTH_CONNECTIONS);
    let mut kept: Vec<Subscription> = Vec::with_capacity(limit * DEEP_PER_CONNECTION);
    for instrument in wanted {
        if kept.len() == limit * DEEP_PER_CONNECTION {
            break;
        }
        if !kept.contains(instrument) {
            kept.push(instrument.clone());
        }
    }

    let mut slots: Slots = (0..limit)
        .map(|at| {
            held.get(at)
                .map(|slot| {
                    slot.iter()
                        .filter(|instrument| kept.contains(instrument))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    for instrument in kept {
        if slots.iter().any(|slot| slot.contains(&instrument)) {
            continue;
        }
        if let Some(slot) = slots
            .iter_mut()
            .find(|slot| slot.len() < DEEP_PER_CONNECTION)
        {
            slot.insert(instrument);
        }
    }
    slots
}

pub(crate) fn changes(
    live: &BTreeSet<Subscription>,
    next: &BTreeSet<Subscription>,
) -> (Vec<Subscription>, Vec<Subscription>) {
    (
        next.difference(live).cloned().collect(),
        live.difference(next).cloned().collect(),
    )
}

#[cfg(test)]
#[path = "../../tests/dhan/depth_slots.rs"]
mod tests;
