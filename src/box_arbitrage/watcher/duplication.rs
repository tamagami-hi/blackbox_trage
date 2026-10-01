use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::outcome::{Candidate, Detection, Evaluation, Qualifying};
use crate::box_arbitrage::execution::line::{InFlight, Pair, pair_of};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::margin::admission::{Blocked, Headroom};
use crate::common::money::Money;
use crate::control::profiles::Duplication;

#[derive(Debug, Default)]
pub(crate) struct Taken<'held> {
    pairs: BTreeSet<Pair<'held>>,
    unsettled: BTreeSet<&'held str>,
}

impl<'held> Taken<'held> {
    pub(crate) fn of(
        duplication: Duplication,
        live: &'held Exposure,
        in_flight: &'held InFlight,
    ) -> Self {
        if duplication != Duplication::MultiplePerUnderlying {
            return Self::default();
        }
        Self {
            pairs: live
                .live_keys
                .iter()
                .chain(&in_flight.entries)
                .filter_map(|key| pair_of(key))
                .collect(),
            unsettled: live
                .unsettled
                .iter()
                .map(AsRef::as_ref)
                .chain(
                    in_flight
                        .entries
                        .iter()
                        .filter_map(|key| key.split_once('|').map(|(symbol, _)| symbol)),
                )
                .collect(),
        }
    }

    pub(crate) fn unsettled(&self, symbol: &str) -> bool {
        self.unsettled.contains(symbol)
    }

    pub(crate) fn holds(&self, symbol: &str, expiry: &str, lower: i64, upper: i64) -> bool {
        !self.pairs.is_empty() && self.pairs.contains(&(symbol, expiry, lower, upper))
    }
}

#[derive(Debug)]
pub(crate) struct Picks {
    every: bool,
    held: Vec<(Candidate, Money)>,
}

impl Picks {
    pub(crate) fn of(duplication: Duplication) -> Self {
        Self {
            every: duplication == Duplication::MultiplePerUnderlying,
            held: Vec::new(),
        }
    }

    pub(crate) fn offer(&mut self, candidate: Candidate, required: Money) {
        let slot = if self.every {
            self.held.iter_mut().find(|(held, _)| {
                (held.lower_strike_units, held.upper_strike_units)
                    == (candidate.lower_strike_units, candidate.upper_strike_units)
            })
        } else {
            self.held.first_mut()
        };
        match slot {
            Some(held) if better(&candidate, &held.0) => *held = (candidate, required),
            Some(_) => {}
            None => self.held.push((candidate, required)),
        }
    }

    pub(crate) fn into_held(self) -> Vec<(Candidate, Money)> {
        self.held
    }
}

#[derive(Debug)]
pub(crate) struct Deferred {
    pub(crate) candidate: Candidate,
    pub(crate) required: Money,
    pub(crate) detection: usize,
}

pub(crate) fn settle_best(
    outcome: &mut Evaluation,
    headroom: &mut Headroom,
    (live, in_flight): (&Exposure, &InFlight),
    found: Option<&mut Detection>,
    (mut proposal, required): (Candidate, Money),
) -> Qualifying {
    let box_id = proposal.box_id();
    let underlying_held =
        live.holds_underlying(&proposal.symbol) || in_flight.holds_underlying(&proposal.symbol);
    if let Some(seen) = found {
        seen.best_net = proposal.economics.expected_net;
        seen.gross_edge = proposal.economics.gross_edge;
        seen.margin_required = required;
        seen.lower_strike_units = proposal.lower_strike_units;
        seen.upper_strike_units = proposal.upper_strike_units;
        seen.direction = proposal.direction;
    }
    if live.is_live(&box_id) {
        outcome.duplication.already_live += 1;
        Qualifying::AlreadyLive
    } else if in_flight.holds_entry(&box_id) {
        outcome.duplication.in_flight += 1;
        Qualifying::InFlight
    } else if underlying_held {
        outcome.duplication.underlying_held += 1;
        Qualifying::UnderlyingHeld
    } else {
        proposal.headroom = headroom.remaining();
        if headroom.reserve_for_proposal(required) {
            outcome.admission.admitted += 1;
            outcome.proposals.push(proposal);
            Qualifying::Proposed
        } else {
            outcome.admission.record(Blocked::InsufficientHeadroom);
            Qualifying::ShortOfHeadroom
        }
    }
}

pub(crate) fn settle_every(
    outcome: &mut Evaluation,
    headroom: &mut Headroom,
    mut deferred: Vec<Deferred>,
) {
    deferred.sort_by(|left, right| ranked(&left.candidate, &right.candidate));
    let mut proposed_in = BTreeSet::new();
    let mut short_in = BTreeSet::new();
    for Deferred {
        mut candidate,
        required,
        detection,
    } in deferred
    {
        candidate.headroom = headroom.remaining();
        let fits = candidate
            .headroom
            .is_some_and(|remaining| required <= remaining);
        if fits && headroom.reserve_for_proposal(required) {
            outcome.admission.admitted += 1;
            outcome.proposals.push(candidate);
            proposed_in.insert(detection);
        } else {
            outcome.admission.record(Blocked::InsufficientHeadroom);
            short_in.insert(detection);
        }
    }
    for (at, seen) in outcome.detected.iter_mut().enumerate() {
        if proposed_in.contains(&at) {
            seen.status = Qualifying::Proposed;
        } else if short_in.contains(&at) {
            seen.status = Qualifying::ShortOfHeadroom;
        }
    }
}

fn ranked(left: &Candidate, right: &Candidate) -> Ordering {
    right
        .economics
        .expected_net
        .cmp(&left.economics.expected_net)
        .then_with(|| {
            (left.lower_strike_units, left.upper_strike_units)
                .cmp(&(right.lower_strike_units, right.upper_strike_units))
        })
        .then_with(|| left.symbol.cmp(&right.symbol))
}

pub(crate) fn better(candidate: &Candidate, current: &Candidate) -> bool {
    match candidate
        .economics
        .expected_net
        .cmp(&current.economics.expected_net)
    {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => {
            (candidate.lower_strike_units, candidate.upper_strike_units)
                < (current.lower_strike_units, current.upper_strike_units)
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/duplication.rs"]
mod tests;
