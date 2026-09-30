use std::collections::BTreeSet;

use super::depth_packets::DEEP_PER_CONNECTION;
use super::instruments::subscription::Subscription;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::dhan::instruments::segments::ExchangeSegment;

pub(crate) const MAX_DEPTH_CONNECTIONS: usize = 4;
pub(crate) const BASE_DEPTH_SOCKETS: usize = 2;
pub(crate) const DEPTH_SOCKETS_WITH_LIVE: usize = 3;
pub(crate) const THIRD_SOCKET_CONTRACTS: usize = one_box_short_of(BASE_DEPTH_SOCKETS);
pub(crate) const FOURTH_SOCKET_CONTRACTS: usize = one_box_short_of(BASE_DEPTH_SOCKETS + 1);

pub(crate) type Slots = Vec<BTreeSet<Subscription>>;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Tier {
    OpenLeg,
    Qualifying,
    Near,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Want {
    pub(crate) instrument: Subscription,
    pub(crate) tier: Tier,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Capacity {
    pub(crate) ceiling: usize,
    pub(crate) open: usize,
}

pub(crate) fn open_legs(exposure: &Exposure) -> Vec<Want> {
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
        .map(|security_id| Want {
            instrument: Subscription {
                segment: ExchangeSegment::NseFno,
                security_id: security_id.to_string(),
            },
            tier: Tier::OpenLeg,
        })
        .collect()
}

pub(crate) const fn depth_ceiling(live_trading: bool, shed: usize) -> usize {
    let mode = if live_trading {
        DEPTH_SOCKETS_WITH_LIVE
    } else {
        MAX_DEPTH_CONNECTIONS
    };
    mode.saturating_sub(shed)
}

pub(crate) const fn one_box_short_of(open: usize) -> usize {
    (open * DEEP_PER_CONNECTION).saturating_sub(BOX_LEGS)
}

pub(crate) const fn trigger_for(open: usize) -> usize {
    match open {
        BASE_DEPTH_SOCKETS => THIRD_SOCKET_CONTRACTS,
        _ => FOURTH_SOCKET_CONTRACTS,
    }
}

pub(crate) const fn wants_another_socket(demand: usize, open: usize) -> bool {
    demand >= trigger_for(open)
}

pub(crate) fn sockets_wanted(
    demand: usize,
    held: &[BTreeSet<Subscription>],
    ceiling: usize,
) -> usize {
    let base = BASE_DEPTH_SOCKETS.min(ceiling);
    let mut wanted = base;
    while wanted < ceiling && wants_another_socket(demand, wanted) {
        wanted += 1;
    }
    let carrying = held
        .iter()
        .rposition(|slot| !slot.is_empty())
        .map_or(0, |at| at + 1);
    wanted.max(carrying.min(ceiling))
}

pub(crate) fn plan_slots(
    held: &[BTreeSet<Subscription>],
    wanted: &[Want],
    live: &[bool],
    sockets: usize,
) -> Slots {
    let sockets = sockets.min(MAX_DEPTH_CONNECTIONS);
    let usable = |slot: usize| live.get(slot).copied().unwrap_or(false);
    let room = (0..sockets).filter(|slot| usable(*slot)).count() * DEEP_PER_CONNECTION;

    let mut kept: Vec<Subscription> = Vec::with_capacity(room);
    let mut chosen: BTreeSet<&Subscription> = BTreeSet::new();
    for want in wanted {
        if kept.len() == room {
            break;
        }
        if chosen.insert(&want.instrument) {
            kept.push(want.instrument.clone());
        }
    }

    let mut slots: Slots = (0..sockets)
        .map(|at| {
            if !usable(at) {
                return BTreeSet::new();
            }
            held.get(at)
                .map(|slot| {
                    slot.iter()
                        .filter(|instrument| chosen.contains(instrument))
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
            .enumerate()
            .filter(|(at, slot)| usable(*at) && slot.len() < DEEP_PER_CONNECTION)
            .map(|(_, slot)| slot)
            .next()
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
