use std::collections::BTreeMap;
use std::sync::Arc;

use super::cover::Deeper;
use super::exact::Books;
use crate::box_arbitrage::execution::orders::{Command, EntryOrder, Pricing};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Role};
use crate::box_arbitrage::watcher::deep_stage::{DeepCheck, DeepPair, DeepTerms, deep_check};
use crate::dhan::feed_packets::{DEPTH_LEVELS, Depth};
use crate::market_data::deep::DeepQuote;
use crate::market_data::snapshot::EvaluationSnapshot;

pub(crate) trait Compare {
    fn latest(&self) -> Option<Arc<EvaluationSnapshot>> {
        None
    }

    fn compared(&self, _agreement: &Agreement) {}
}

pub(crate) type Touch = [Option<i64>; 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Disagreement {
    pub(crate) security_id: i32,
    pub(crate) quote: Touch,
    pub(crate) deep: Touch,
    pub(crate) at_ms: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Agreement {
    pub(crate) compared: u64,
    pub(crate) touch_agreed: u64,
    pub(crate) five_agreed: u64,
    pub(crate) both_passed: u64,
    pub(crate) both_refused: u64,
    pub(crate) deep_passed_quote_refused: u64,
    pub(crate) deep_refused_quote_passed: u64,
    pub(crate) not_comparable: u64,
    pub(crate) last_disagreement: Option<Disagreement>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    NotAnEntry,
    NotComparable,
    Deep(bool),
}

pub(crate) type Held = BTreeMap<i32, DeepQuote>;

pub(crate) fn held(snapshot: Option<&EvaluationSnapshot>, ids: &[i32]) -> Held {
    let Some(snapshot) = snapshot else {
        return Held::new();
    };
    let live: BTreeMap<i32, &DeepQuote> = snapshot
        .deep
        .iter()
        .filter(|book| book.live)
        .map(|book| (book.security_id, book))
        .collect();
    ids.iter()
        .filter_map(|id| live.get(id).map(|book| (*id, **book)))
        .collect()
}

fn quote_touch(depth: &Depth) -> Touch {
    [depth[0].bid.price_units, depth[0].ask.price_units]
}

fn deep_touch(book: &DeepQuote) -> Touch {
    [book.bids[0].price_units, book.asks[0].price_units]
}

fn five_agree(depth: &Depth, book: &DeepQuote) -> bool {
    (0..DEPTH_LEVELS).all(|level| {
        let (bid, ask) = (depth[level].bid, depth[level].ask);
        let (deep_bid, deep_ask) = (book.bids[level], book.asks[level]);
        (bid.price_units, bid.quantity) == (deep_bid.price_units, deep_bid.quantity)
            && (ask.price_units, ask.quantity) == (deep_ask.price_units, deep_ask.quantity)
    })
}

pub(crate) fn deeper(
    quoted: &[Depth; BOX_LEGS],
    ids: [i32; BOX_LEGS],
    (at_send, at_answer): (&Held, &Held),
) -> Deeper {
    std::array::from_fn(|at| {
        [at_answer.get(&ids[at]), at_send.get(&ids[at])]
            .into_iter()
            .flatten()
            .find(|book| five_agree(&quoted[at], book))
            .copied()
    })
}

pub(crate) fn contracts(books: &Books, at_send: &Held, at_answer: &Held, at_ms: i64) -> Agreement {
    let mut agreement = Agreement::default();
    let Books::Read(read) = books else {
        return agreement;
    };
    for (id, depth) in &read.read {
        let moments = [at_send.get(id), at_answer.get(id)];
        let Some(latest) = moments[1].or(moments[0]) else {
            continue;
        };
        agreement.compared += 1;
        let quote = quote_touch(depth);
        if moments
            .iter()
            .flatten()
            .any(|book| deep_touch(book) == quote)
        {
            agreement.touch_agreed += 1;
        } else {
            agreement.last_disagreement = Some(Disagreement {
                security_id: *id,
                quote,
                deep: deep_touch(latest),
                at_ms,
            });
        }
        if moments.iter().flatten().any(|book| five_agree(depth, book)) {
            agreement.five_agreed += 1;
        }
    }
    agreement
}

pub(crate) fn verdict(command: &Command, sent: Option<&EvaluationSnapshot>) -> Verdict {
    let Command::Enter(order) = command else {
        return Verdict::NotAnEntry;
    };
    sent.map_or(Verdict::NotComparable, |snapshot| {
        deep_verdict(order, snapshot)
    })
}

fn deep_verdict(order: &EntryOrder, snapshot: &EvaluationSnapshot) -> Verdict {
    let proposal = &order.proposal;
    let mut legs_at = [0; BOX_LEGS];
    for (at, role) in Role::ORDER.into_iter().enumerate() {
        let book = proposal
            .legs
            .iter()
            .find(|leg| leg.role == role)
            .and_then(|leg| {
                snapshot
                    .deep
                    .iter()
                    .find(|book| book.security_id == leg.security_id && book.live)
            });
        let Some(book) = book else {
            return Verdict::NotComparable;
        };
        legs_at[at] = book.at;
    }
    let pad_percent = match order.quoting.pricing {
        Pricing::Depth { pad_percent } => pad_percent,
        Pricing::Touch => 0,
    };
    let checked = deep_check(
        snapshot,
        DeepPair {
            legs_at,
            direction: proposal.direction,
            width_units: proposal.width_units,
            quantity: proposal.quantity,
        },
        DeepTerms {
            card: &order.card,
            pad_percent,
            budgets: &order.budgets,
        },
    );
    match checked {
        DeepCheck::Passed(_) => Verdict::Deep(true),
        DeepCheck::Short(_) | DeepCheck::Unfilled => Verdict::Deep(false),
        DeepCheck::AwaitingDepth => Verdict::NotComparable,
    }
}

impl Agreement {
    pub(crate) fn entry(&mut self, verdict: Verdict, quote_passed: bool) {
        match (verdict, quote_passed) {
            (Verdict::NotAnEntry, _) => {}
            (Verdict::NotComparable, _) => self.not_comparable += 1,
            (Verdict::Deep(true), true) => self.both_passed += 1,
            (Verdict::Deep(false), false) => self.both_refused += 1,
            (Verdict::Deep(true), false) => self.deep_passed_quote_refused += 1,
            (Verdict::Deep(false), true) => self.deep_refused_quote_passed += 1,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/agreement.rs"]
mod tests;
