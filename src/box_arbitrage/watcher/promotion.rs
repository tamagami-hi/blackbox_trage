use std::collections::{BTreeMap, BTreeSet};

use super::outcome::{WatchAsk, WatchBox};
use super::watchlist::nearness;
use crate::box_arbitrage::execution::orders::{Because, QuoteRefusal, Refused, Refutation};
use crate::box_arbitrage::margin::confirm::{stale_legs, summary_of};
use crate::box_arbitrage::margin::poll::{Legs, QuotedLegs};
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, Role, expected_net, net_debit, signed_payoff,
};
use crate::common::depth::Side;
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::Money;
use crate::dhan::feed_packets::Depth;
use crate::market_data::snapshot::EvaluationSnapshot;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PromotionCounts {
    pub(crate) waiting: usize,
    pub(crate) promoted: usize,
    pub(crate) refused: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Promotions {
    asked: BTreeMap<Legs, i64>,
    promoted: BTreeSet<Legs>,
    refuted: Vec<Refutation>,
    refused: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Sifted {
    pub(crate) promoted: Vec<WatchBox>,
    pub(crate) asked: Vec<Legs>,
    pub(crate) refusals: Vec<QuoteRefusal>,
    pub(crate) counts: PromotionCounts,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sieve<'sieve> {
    pub(crate) snapshot: &'sieve EvaluationSnapshot,
    pub(crate) quoted: &'sieve QuotedLegs,
    pub(crate) card: &'sieve RateCard,
    pub(crate) near_percent: Option<u32>,
    pub(crate) now_ms: i64,
}

pub(crate) fn net_at(ask: &WatchAsk, books: &[Depth; BOX_LEGS], card: &RateCard) -> Option<Money> {
    let mut walked = [(Side::Buy, Money::ZERO); BOX_LEGS];
    let mut entry_charges = Money::ZERO;
    let mut exit_charges = Money::ZERO;
    for (at, role) in Role::ORDER.into_iter().enumerate() {
        let side = role.entry_side(ask.direction);
        let summary = summary_of(&books[at], side, ask.quantity, ask.pricing)?;
        entry_charges = entry_charges.add(LegCharges::of(card, side, summary.turnover)?.total)?;
        exit_charges =
            exit_charges.add(LegCharges::of(card, side.reversed(), summary.turnover)?.total)?;
        walked[at] = (side, summary.turnover);
    }
    let gross_edge =
        signed_payoff(ask.direction, ask.width_units, ask.quantity)?.sub(net_debit(walked)?)?;
    expected_net(gross_edge, entry_charges, exit_charges, &ask.budgets)
}

fn clears(net: Money, gate: Money, near_percent: Option<u32>) -> bool {
    net >= gate || near_percent.is_some_and(|percent| nearness(net, gate, percent).is_some())
}

fn quoted_since(quoted: &QuotedLegs, ids: Legs, since_ms: i64) -> Option<[Depth; BOX_LEGS]> {
    let [a, b, c, d] = ids.map(|id| {
        quoted
            .get(&id)
            .filter(|leg| leg.at_ms >= since_ms)
            .map(|leg| leg.depth)
    });
    Some([a?, b?, c?, d?])
}

fn revisions_of(snapshot: &EvaluationSnapshot, ask: &WatchAsk) -> [u64; BOX_LEGS] {
    ask.legs_at.map(|at| {
        snapshot
            .contract(at)
            .map_or(0, |contract| contract.book_revision)
    })
}

fn refusal(held: &WatchBox, books: &[Depth; BOX_LEGS], sieve: &Sieve<'_>) -> QuoteRefusal {
    let ask = &held.ask;
    let feed: [(Side, Depth); BOX_LEGS] = std::array::from_fn(|at| {
        let side = Role::ORDER[at].entry_side(ask.direction);
        let depth = sieve
            .snapshot
            .contract(ask.legs_at[at])
            .map_or_else(Depth::default, |contract| contract.depth);
        (side, depth)
    });
    let box_key = format!(
        "{} {}",
        held.contract_ids.map(|id| id.to_string()).join("-"),
        ask.direction.label()
    );
    QuoteRefusal {
        detail: format!(
            "{box_key} was not put on the 20-level socket: at Dhan's quote it no longer reaches \
             its near share of the gate"
        ),
        box_key,
        refused: Refused::Promotion,
        because: Because::Price,
        refutation: Refutation {
            security_ids: held.contract_ids,
            direction: ask.direction,
            generation: sieve.snapshot.generation,
            stale: stale_legs(&feed, Some(books), revisions_of(sieve.snapshot, ask)),
            until_ms: None,
        },
    }
}

impl Promotions {
    pub(crate) fn sift(&mut self, watch: Vec<WatchBox>, sieve: &Sieve<'_>) -> Sifted {
        let wanted: BTreeSet<Legs> = watch.iter().map(|held| held.contract_ids).collect();
        self.asked.retain(|ids, _| wanted.contains(ids));
        self.promoted.retain(|ids| wanted.contains(ids));
        self.refuted
            .retain(|held| wanted.contains(&held.security_ids));
        let mut sifted = Sifted::default();
        for held in watch {
            let ids = held.contract_ids;
            if self.promoted.contains(&ids) {
                sifted.promoted.push(held);
                continue;
            }
            let revisions = revisions_of(sieve.snapshot, &held.ask);
            if self.refuted.iter().any(|refuted| {
                refuted.still_holds(
                    ids,
                    held.ask.direction,
                    sieve.snapshot.generation,
                    revisions,
                    sieve.now_ms,
                )
            }) {
                continue;
            }
            let since_ms = *self.asked.entry(ids).or_insert(sieve.now_ms);
            let Some(books) = quoted_since(sieve.quoted, ids, since_ms) else {
                sifted.asked.push(ids);
                continue;
            };
            self.asked.remove(&ids);
            let passed = net_at(&held.ask, &books, sieve.card)
                .is_some_and(|net| clears(net, held.ask.budgets.entry_gate, sieve.near_percent));
            if passed {
                self.promoted.insert(ids);
                sifted.promoted.push(held);
            } else {
                let refused = refusal(&held, &books, sieve);
                self.refuted.push(refused.refutation);
                self.refused += 1;
                sifted.refusals.push(refused);
            }
        }
        sifted.counts = PromotionCounts {
            waiting: sifted.asked.len(),
            promoted: self.promoted.len(),
            refused: self.refused,
        };
        sifted
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/promotion.rs"]
mod tests;
