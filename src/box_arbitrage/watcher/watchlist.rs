use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::outcome::{WatchBox, WatchRank};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::money::Money;
use crate::dhan::depth_packets::DEEP_PER_CONNECTION;
use crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::subscription::Subscription;

pub(crate) const MAX_WATCHED_BOXES: usize = DEEP_PER_CONNECTION * MAX_DEPTH_CONNECTIONS / BOX_LEGS;

pub(crate) fn watched_boxes(depth_sockets: usize) -> usize {
    DEEP_PER_CONNECTION * depth_sockets.min(MAX_DEPTH_CONNECTIONS) / BOX_LEGS
}

fn standing(rank: WatchRank) -> (u8, Reverse<i64>) {
    match rank {
        WatchRank::Qualifying => (0, Reverse(i64::MAX)),
        WatchRank::Near { nearness_bp } => (1, Reverse(nearness_bp)),
    }
}

pub(crate) fn nearness(net: Money, gate: Money, near_percent: u32) -> Option<i64> {
    if !gate.is_positive() || !net.is_positive() {
        return None;
    }
    let reaches =
        net.units().checked_mul(100)? >= gate.units().checked_mul(i128::from(near_percent))?;
    let basis_points = net.units().checked_mul(10_000)?.checked_div(gate.units())?;
    reaches.then(|| i64::try_from(basis_points).ok()).flatten()
}

#[derive(Debug, Default)]
pub(crate) struct NearList {
    boxes: Vec<WatchBox>,
}

impl NearList {
    pub(crate) fn offer(&mut self, candidate: WatchBox) {
        if let Some(held) = self
            .boxes
            .iter_mut()
            .find(|held| held.contract_ids == candidate.contract_ids)
        {
            if standing(candidate.rank) < standing(held.rank) {
                *held = candidate;
            }
            return;
        }
        if self.boxes.len() < MAX_WATCHED_BOXES {
            self.boxes.push(candidate);
            return;
        }
        let worst = self.boxes.iter_mut().max_by_key(|held| standing(held.rank));
        if let Some(worst) = worst
            && standing(candidate.rank) < standing(worst.rank)
        {
            *worst = candidate;
        }
    }

    pub(crate) fn ranked(mut self) -> Vec<WatchBox> {
        self.boxes.sort_by_key(|held| standing(held.rank));
        self.boxes
    }
}

#[derive(Debug, Default)]
pub(crate) struct Watchlist {
    held: BTreeMap<[i32; BOX_LEGS], (WatchRank, i64)>,
}

impl Watchlist {
    pub(crate) fn update(
        &mut self,
        watch: &[WatchBox],
        now_ms: i64,
        linger_ms: i64,
        cap: usize,
    ) -> Vec<Subscription> {
        for seen in watch {
            self.held.insert(seen.contract_ids, (seen.rank, now_ms));
        }
        self.held
            .retain(|_, (_, seen_ms)| now_ms.saturating_sub(*seen_ms) <= linger_ms);
        let mut ordered: Vec<(&[i32; BOX_LEGS], &(WatchRank, i64))> = self.held.iter().collect();
        ordered.sort_by_key(|(_, (rank, seen_ms))| (standing(*rank), Reverse(*seen_ms)));
        ordered
            .into_iter()
            .take(cap)
            .flat_map(|(ids, _)| ids.iter())
            .map(|security_id| Subscription {
                segment: ExchangeSegment::NseFno,
                security_id: security_id.to_string(),
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/watchlist.rs"]
mod tests;
