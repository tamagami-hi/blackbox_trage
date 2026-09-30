use std::collections::BTreeMap;
use std::sync::Arc;

use super::cover::Deeper;
use super::exact::Books;
use crate::box_arbitrage::execution::orders::{Command, EntryOrder, Pricing};
use crate::box_arbitrage::execution::records::{EntrySources, SourcedLeg};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Role};
use crate::box_arbitrage::watcher::deep_stage::{
    DeepCheck, DeepPair, DeepTerms, deep_walk, priced, turnovers,
};
use crate::common::money::Money;
use crate::dhan::feed_packets::Depth;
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
    pub(crate) touch_gaps: Vec<i64>,
    pub(crate) deep_ages_us: Vec<u64>,
    pub(crate) net_gaps: Vec<i128>,
    pub(crate) both_passed: u64,
    pub(crate) both_refused: u64,
    pub(crate) deep_passed_quote_refused: u64,
    pub(crate) deep_refused_quote_passed: u64,
    pub(crate) not_comparable: u64,
    pub(crate) last_disagreement: Option<Disagreement>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DeepRead {
    pub(crate) passed: bool,
    pub(crate) net: Option<Money>,
    pub(crate) turnovers: Option<[Money; BOX_LEGS]>,
    pub(crate) ages_us: [Option<u64>; BOX_LEGS],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    NotAnEntry,
    NotComparable,
    Deep(DeepRead),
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

pub(crate) fn freshest(ids: [i32; BOX_LEGS], (at_send, at_answer): (&Held, &Held)) -> Deeper {
    std::array::from_fn(|at| at_answer.get(&ids[at]).or(at_send.get(&ids[at])).copied())
}

pub(crate) fn contracts(books: &Books, at_send: &Held, at_answer: &Held, at_ms: i64) -> Agreement {
    let mut agreement = Agreement::default();
    let Books::Read(read) = books else {
        return agreement;
    };
    for (id, depth) in &read.read {
        let Some(latest) = at_answer.get(id).or(at_send.get(id)) else {
            continue;
        };
        agreement.compared += 1;
        let quote = quote_touch(depth);
        let deep = deep_touch(latest);
        for (quoted, streamed) in quote.into_iter().zip(deep) {
            if let (Some(quoted), Some(streamed)) = (quoted, streamed) {
                agreement
                    .touch_gaps
                    .push(streamed.abs_diff(quoted).try_into().unwrap_or(i64::MAX));
            }
        }
        if let Some(age_us) = latest.age_us {
            agreement.deep_ages_us.push(age_us);
        }
        if deep != quote {
            agreement.last_disagreement = Some(Disagreement {
                security_id: *id,
                quote,
                deep,
                at_ms,
            });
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
    let mut ages_us = [None; BOX_LEGS];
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
        ages_us[at] = book.age_us;
    }
    let pad_percent = match order.quoting.pricing {
        Pricing::Depth { pad_percent } => pad_percent,
        Pricing::Touch => 0,
    };
    let pair = DeepPair {
        legs_at,
        direction: proposal.direction,
        width_units: proposal.width_units,
        quantity: proposal.quantity,
    };
    let walked = match deep_walk(snapshot, pair, pad_percent) {
        Ok(walked) => walked,
        Err(DeepCheck::AwaitingDepth) => return Verdict::NotComparable,
        Err(_) => {
            return Verdict::Deep(DeepRead {
                passed: false,
                net: None,
                turnovers: None,
                ages_us,
            });
        }
    };
    let terms = DeepTerms {
        card: &order.card,
        pad_percent,
        budgets: &order.budgets,
    };
    let net = priced(pair, terms, turnovers(&walked)).map(|economics| economics.expected_net);
    Verdict::Deep(DeepRead {
        passed: net.is_some_and(|net| net >= order.budgets.entry_gate),
        net,
        turnovers: Some(walked.map(|leg| leg.turnover)),
        ages_us,
    })
}

pub(crate) fn sources_of(
    (feed_turnovers, feed_net): ([Money; BOX_LEGS], Money),
    verdict: Verdict,
    quoted: &EntryOrder,
) -> EntrySources {
    let deep = match verdict {
        Verdict::Deep(read) => Some(read),
        Verdict::NotAnEntry | Verdict::NotComparable => None,
    };
    let legs = &quoted.proposal.legs;
    EntrySources {
        feed_net_units: feed_net.units(),
        deep_net_units: deep.and_then(|read| read.net).map(Money::units),
        deep_passed: deep.map(|read| read.passed),
        quote_net_units: Some(quoted.proposal.expected_net.units()),
        legs: std::array::from_fn(|at| {
            let by_role = Role::ORDER
                .iter()
                .position(|role| *role == legs[at].role)
                .unwrap_or(at);
            SourcedLeg {
                feed_turnover_units: feed_turnovers[at].units(),
                deep_turnover_units: deep
                    .and_then(|read| read.turnovers)
                    .map(|turnovers| turnovers[by_role].units()),
                deep_age_us: deep.and_then(|read| read.ages_us[by_role]),
                quote_turnover_units: Some(legs[at].reference_turnover.units()),
            }
        }),
    }
}

impl Agreement {
    pub(crate) fn entry(&mut self, verdict: Verdict, quote_net: Option<Money>) {
        let Verdict::Deep(read) = verdict else {
            if verdict == Verdict::NotComparable {
                self.not_comparable += 1;
            }
            return;
        };
        match (read.passed, quote_net.is_some()) {
            (true, true) => self.both_passed += 1,
            (false, false) => self.both_refused += 1,
            (true, false) => self.deep_passed_quote_refused += 1,
            (false, true) => self.deep_refused_quote_passed += 1,
        }
        if let (Some(deep), Some(quote)) = (read.net, quote_net)
            && let Some(gap) = deep.sub(quote)
        {
            self.net_gaps.push(gap.units());
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/agreement.rs"]
mod tests;
