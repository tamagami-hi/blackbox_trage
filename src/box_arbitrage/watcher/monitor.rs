use std::sync::Arc;

use crate::box_arbitrage::execution::orders::ExitBasis;
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::margin::poll::QuotedLegs;
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, ClosingLeg, DeepLeg, ExitPolicy, ExitReason, Forced, LegQuote, OpenBox,
    evaluate_exit, plan_exit, plan_exit_deep,
};
use crate::box_arbitrage::strategy::thresholds::PerUnit;
use crate::common::fees::RateCard;
use crate::common::money::Money;
use crate::dhan::feed_packets::Depth;
use crate::market_data::snapshot::EvaluationSnapshot;

const NO_LIVE_BOOK: &str = "a leg's book is not live on this pass";
const NO_CLOSING_FILL: &str = "the closing book cannot fill every leg";
const NO_THRESHOLD: &str = "the profile sets no exit threshold at this quantity";
const NO_EXIT_MATHS: &str = "the exit maths did not fit the money type";
const NO_QUOTE: &str = "waiting for Dhan's quote to track this box";

#[derive(Clone, Debug)]
pub(crate) struct MonitoredBox {
    pub(crate) intent: Arc<str>,
    pub(crate) position: OpenBox,
    pub(crate) legs: [usize; BOX_LEGS],
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) expiring: bool,
    pub(crate) expires_today: bool,
    pub(crate) mode: Mode,
    pub(crate) opened_at_ms: i64,
    pub(crate) requested: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Priced {
    pub(crate) net_pnl: Money,
    pub(crate) realisable_net: Money,
    pub(crate) floor_net: Money,
    pub(crate) remaining_edge: Money,
    pub(crate) closing_credit: Money,
    pub(crate) profit_target: Money,
    pub(crate) convergence_threshold: Money,
    pub(crate) minimum_exit_net: Money,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Mark {
    Priced(Priced),
    Unpriced(&'static str),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MarkBook {
    Feed,
    Depth20,
    Quote,
}

impl MarkBook {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Feed => "5-level feed",
            Self::Depth20 => "20-level depth",
            Self::Quote => "Dhan's quote",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Prequote<'quotes> {
    pub(crate) quoted: &'quotes QuotedLegs,
    pub(crate) lead_ms: i64,
    pub(crate) hold_ms: i64,
    pub(crate) now_ms: i64,
    pub(crate) quote_only: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct BoxMark {
    pub(crate) intent: Arc<str>,
    pub(crate) mode: Mode,
    pub(crate) opened_at_ms: i64,
    pub(crate) book_age_us: Option<u64>,
    pub(crate) book: MarkBook,
    pub(crate) mark: Mark,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DrainScope {
    Nothing,
    ExpiringToday,
    Everything,
}

#[derive(Clone, Debug)]
pub(crate) struct ExitSignal {
    pub(crate) intent: Arc<str>,
    pub(crate) reason: ExitReason,
    pub(crate) forced: bool,
    pub(crate) net_pnl: Money,
    pub(crate) realisable_net: Money,
    pub(crate) remaining_edge: Money,
    pub(crate) closing_credit: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) closing: [ClosingLeg; BOX_LEGS],
    pub(crate) quotes: [Depth; BOX_LEGS],
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) tick_units: [i64; BOX_LEGS],
    pub(crate) basis: ExitBasis,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct MonitorCounts {
    pub(crate) monitored: usize,
    pub(crate) unpriced: usize,
    pub(crate) converged: usize,
    pub(crate) captured: usize,
    pub(crate) expiry: usize,
    pub(crate) drained: usize,
    pub(crate) manual: usize,
    pub(crate) carried: usize,
    pub(crate) awaiting_prequote: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MonitorOutcome {
    pub(crate) counts: MonitorCounts,
    pub(crate) signals: Vec<ExitSignal>,
    pub(crate) marks: Vec<BoxMark>,
}

fn oldest_book_age_us(snapshot: &EvaluationSnapshot, legs: [usize; BOX_LEGS]) -> Option<u64> {
    legs.iter().try_fold(0, |oldest: u64, at| {
        let observed = snapshot
            .contract(*at)
            .and_then(|contract| contract.observed_us)?;
        Some(oldest.max(snapshot.captured_us.saturating_sub(observed)))
    })
}

fn marked(held: &MonitoredBox, read: Read, mark: Mark) -> BoxMark {
    BoxMark {
        intent: Arc::clone(&held.intent),
        mode: held.mode,
        opened_at_ms: held.opened_at_ms,
        book_age_us: read.age_us,
        book: read.book,
        mark,
    }
}

#[derive(Clone, Copy, Debug)]
struct Read {
    age_us: Option<u64>,
    book: MarkBook,
}

fn deep_age_us(snapshot: &EvaluationSnapshot, legs: [usize; BOX_LEGS]) -> Option<u64> {
    legs.iter().try_fold(0, |oldest: u64, at| {
        let age = snapshot.deep_book(*at).and_then(|deep| deep.age_us)?;
        Some(oldest.max(age))
    })
}

fn deep_legs(
    snapshot: &EvaluationSnapshot,
    legs: [usize; BOX_LEGS],
) -> Option<[DeepLeg; BOX_LEGS]> {
    let leg = |at: usize| {
        let deep = snapshot.deep_book(at).filter(|deep| deep.live)?;
        let contract = snapshot.contract(at)?;
        Some(DeepLeg {
            bids: deep.bids,
            asks: deep.asks,
            terms: contract.terms,
        })
    };
    Some([leg(legs[0])?, leg(legs[1])?, leg(legs[2])?, leg(legs[3])?])
}

fn closing_of(
    snapshot: &EvaluationSnapshot,
    held: &MonitoredBox,
    legs: &[LegQuote; BOX_LEGS],
    card: &RateCard,
) -> (Read, Option<[ClosingLeg; BOX_LEGS]>) {
    if let Some(deep) = deep_legs(snapshot, held.legs) {
        let read = Read {
            age_us: deep_age_us(snapshot, held.legs),
            book: MarkBook::Depth20,
        };
        return (read, plan_exit_deep(&held.position, &deep, card).ok());
    }
    let read = Read {
        age_us: oldest_book_age_us(snapshot, held.legs),
        book: MarkBook::Feed,
    };
    (read, plan_exit(&held.position, legs, card).ok())
}

fn prequoted(
    prequote: &Prequote<'_>,
    held: &MonitoredBox,
    legs: &[LegQuote; BOX_LEGS],
) -> Option<(Read, [LegQuote; BOX_LEGS])> {
    let from_ms = held.opened_at_ms.saturating_add(prequote.lead_ms);
    let mut quoted = *legs;
    let mut oldest_ms = prequote.now_ms;
    for (at, id) in held.security_ids.iter().enumerate() {
        let leg = prequote.quoted.get(id).filter(|leg| leg.at_ms >= from_ms)?;
        quoted[at].depth = leg.depth;
        oldest_ms = oldest_ms.min(leg.at_ms);
    }
    let age_us = u64::try_from(prequote.now_ms.saturating_sub(oldest_ms))
        .ok()
        .map(|ms| ms.saturating_mul(1_000));
    let read = Read {
        age_us,
        book: MarkBook::Quote,
    };
    Some((read, quoted))
}

pub(crate) fn monitor_quoted(
    snapshot: &EvaluationSnapshot,
    positions: &[MonitoredBox],
    (policy, per_unit, card): (&ExitPolicy, &PerUnit, &RateCard),
    scope: DrainScope,
    prequote: Option<Prequote<'_>>,
) -> MonitorOutcome {
    let mut outcome = MonitorOutcome::default();
    outcome.counts.monitored = positions.len();

    for held in positions {
        let quote_only = prequote.is_some_and(|pre| pre.quote_only);
        let Some(legs) = leg_quotes(snapshot, held.legs, quote_only) else {
            let read = Read {
                age_us: oldest_book_age_us(snapshot, held.legs),
                book: MarkBook::Feed,
            };
            outcome.counts.unpriced += 1;
            outcome
                .marks
                .push(marked(held, read, Mark::Unpriced(NO_LIVE_BOOK)));
            continue;
        };
        let pre = prequote.map(|pre| {
            let past_hold = pre.now_ms.saturating_sub(held.opened_at_ms) >= pre.hold_ms;
            (prequoted(&pre, held, &legs), past_hold)
        });
        if quote_only && matches!(pre, Some((None, _))) && !forced_exit(held, scope) {
            outcome.counts.unpriced += 1;
            outcome.counts.awaiting_prequote += 1;
            outcome.marks.push(marked(
                held,
                Read {
                    age_us: None,
                    book: MarkBook::Quote,
                },
                Mark::Unpriced(NO_QUOTE),
            ));
            continue;
        }
        let (read, legs, closing) = match pre {
            Some((Some((read, quoted)), _)) => {
                (read, quoted, plan_exit(&held.position, &quoted, card).ok())
            }
            _ if quote_only => {
                let read = Read {
                    age_us: oldest_book_age_us(snapshot, held.legs),
                    book: MarkBook::Feed,
                };
                let closing = leg_quotes(snapshot, held.legs, false)
                    .and_then(|live| plan_exit(&held.position, &live, card).ok());
                (read, legs, closing)
            }
            _ => {
                let (read, closing) = closing_of(snapshot, held, &legs, card);
                (read, legs, closing)
            }
        };
        let awaiting_prequote = matches!(pre, Some((None, true)));
        let Some(closing) = closing else {
            outcome.counts.unpriced += 1;
            outcome
                .marks
                .push(marked(held, read, Mark::Unpriced(NO_CLOSING_FILL)));
            continue;
        };
        let forced = if held.requested {
            Forced::Manual
        } else {
            match scope {
                DrainScope::Everything => Forced::Drain,
                DrainScope::ExpiringToday if held.expires_today => Forced::Drain,
                DrainScope::ExpiringToday => {
                    outcome.counts.carried += 1;
                    Forced::No
                }
                DrainScope::Nothing => Forced::No,
            }
        };
        let forced = if held.expiring && forced == Forced::No {
            Forced::ExpirySafety
        } else {
            forced
        };
        let Some(policy) = per_unit.exit(policy, held.position.quantity) else {
            outcome.counts.unpriced += 1;
            outcome
                .marks
                .push(marked(held, read, Mark::Unpriced(NO_THRESHOLD)));
            continue;
        };
        let Ok(economics) = evaluate_exit(&held.position, &closing, &policy, forced) else {
            outcome.counts.unpriced += 1;
            outcome
                .marks
                .push(marked(held, read, Mark::Unpriced(NO_EXIT_MATHS)));
            continue;
        };
        outcome.marks.push(marked(
            held,
            read,
            Mark::Priced(Priced {
                net_pnl: economics.net_pnl,
                realisable_net: economics.realisable_net,
                floor_net: economics.floor_net,
                remaining_edge: economics.remaining_edge,
                closing_credit: economics.closing_credit,
                profit_target: economics.profit_target,
                convergence_threshold: economics.convergence_threshold,
                minimum_exit_net: policy.minimum_exit_net,
            }),
        ));
        let Some(reason) = economics.reason else {
            continue;
        };
        if awaiting_prequote && forced == Forced::No {
            outcome.counts.awaiting_prequote += 1;
            continue;
        }
        match reason {
            ExitReason::EdgeConverged => outcome.counts.converged += 1,
            ExitReason::ProfitCapture => outcome.counts.captured += 1,
            ExitReason::ExpirySafety => outcome.counts.expiry += 1,
            ExitReason::Drain => outcome.counts.drained += 1,
            ExitReason::Manual => outcome.counts.manual += 1,
        }
        outcome.signals.push(ExitSignal {
            intent: Arc::clone(&held.intent),
            reason,
            forced: forced != Forced::No,
            net_pnl: economics.net_pnl,
            realisable_net: economics.realisable_net,
            remaining_edge: economics.remaining_edge,
            closing_credit: economics.closing_credit,
            exit_charge_estimate: economics.exit_charge_estimate,
            closing,
            quotes: std::array::from_fn(|at| legs[at].depth),
            security_ids: held.security_ids,
            tick_units: std::array::from_fn(|at| legs[at].terms.tick_size_units),
            basis: ExitBasis {
                position: held.position,
                policy,
                forced,
                terms: std::array::from_fn(|at| legs[at].terms),
                generation: snapshot.generation,
                book_revisions: held.legs.map(|at| {
                    snapshot
                        .contract(at)
                        .map_or(0, |contract| contract.book_revision)
                }),
            },
        });
    }

    outcome
}

fn leg_quotes(
    snapshot: &EvaluationSnapshot,
    legs: [usize; BOX_LEGS],
    quote_only: bool,
) -> Option<[LegQuote; BOX_LEGS]> {
    let quote = |at: usize| {
        snapshot.contract(at).and_then(|contract| {
            (quote_only || contract.book_live).then_some(LegQuote {
                depth: contract.depth,
                terms: contract.terms,
            })
        })
    };
    Some([
        quote(legs[0])?,
        quote(legs[1])?,
        quote(legs[2])?,
        quote(legs[3])?,
    ])
}

fn forced_exit(held: &MonitoredBox, scope: DrainScope) -> bool {
    held.requested
        || held.expiring
        || matches!(scope, DrainScope::Everything)
        || (scope == DrainScope::ExpiringToday && held.expires_today)
}

pub(crate) fn locate(
    snapshot: &EvaluationSnapshot,
    wanted: [i32; BOX_LEGS],
) -> Option<[usize; BOX_LEGS]> {
    let mut found = [usize::MAX; BOX_LEGS];
    for (at, contract) in snapshot.contracts.iter().enumerate() {
        for (leg, id) in wanted.iter().enumerate() {
            if contract.security_id == *id {
                found[leg] = at;
            }
        }
    }
    if found.contains(&usize::MAX) {
        return None;
    }
    Some(found)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/monitor.rs"]
mod tests;
