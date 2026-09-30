use super::outcome::{DeepCounts, PairEconomics};
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, Direction, EntryBudgets, Role, expected_net, net_debit, signed_payoff,
};
use crate::common::depth::{Side, Walked, thinned, walk_resting};
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Quantity};
use crate::market_data::snapshot::EvaluationSnapshot;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DeepCheck {
    Passed(PairEconomics),
    Short(Money),
    Unfilled,
    AwaitingDepth,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StageTwo {
    Off,
    Confirms,
    Decides,
}

impl StageTwo {
    pub(crate) const fn of(confirmation: bool, decides: bool) -> Self {
        match (confirmation, decides) {
            (false, _) => Self::Off,
            (true, false) => Self::Confirms,
            (true, true) => Self::Decides,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DeepPair {
    pub(crate) legs_at: [usize; BOX_LEGS],
    pub(crate) direction: Direction,
    pub(crate) width_units: i64,
    pub(crate) quantity: Quantity,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DeepTerms<'terms> {
    pub(crate) card: &'terms RateCard,
    pub(crate) pad_percent: u32,
    pub(crate) budgets: &'terms EntryBudgets,
}

pub(crate) fn deep_walk(
    snapshot: &EvaluationSnapshot,
    pair: DeepPair,
    pad_percent: u32,
) -> Result<[Walked; BOX_LEGS], DeepCheck> {
    let mut walked: [Option<Walked>; BOX_LEGS] = [None; BOX_LEGS];
    for (at, role) in Role::ORDER.into_iter().enumerate() {
        let Some(deep) = snapshot
            .deep_book(pair.legs_at[at])
            .filter(|deep| deep.live)
        else {
            return Err(DeepCheck::AwaitingDepth);
        };
        let side = role.entry_side(pair.direction);
        let resting = match side {
            Side::Buy => &deep.asks,
            Side::Sell => &deep.bids,
        };
        let Some(leg) = walk_resting(&thinned(resting, pad_percent), side, pair.quantity) else {
            return Err(DeepCheck::Unfilled);
        };
        walked[at] = Some(leg);
    }
    let [Some(a), Some(b), Some(c), Some(d)] = walked else {
        return Err(DeepCheck::Unfilled);
    };
    Ok([a, b, c, d])
}

pub(crate) fn turnovers(walked: &[Walked; BOX_LEGS]) -> [(Side, Money); BOX_LEGS] {
    walked.map(|leg| (leg.side, leg.turnover))
}

pub(crate) fn deep_check(
    snapshot: &EvaluationSnapshot,
    pair: DeepPair,
    terms: DeepTerms<'_>,
) -> DeepCheck {
    let walked = match deep_walk(snapshot, pair, terms.pad_percent) {
        Ok(walked) => walked,
        Err(check) => return check,
    };
    priced(pair, terms, turnovers(&walked)).map_or(DeepCheck::Unfilled, |economics| {
        if economics.expected_net >= terms.budgets.entry_gate {
            DeepCheck::Passed(economics)
        } else {
            DeepCheck::Short(economics.expected_net)
        }
    })
}

pub(crate) fn confirmed(
    snapshot: &EvaluationSnapshot,
    pair: DeepPair,
    terms: DeepTerms<'_>,
    counts: &mut DeepCounts,
) -> bool {
    match deep_check(snapshot, pair, terms) {
        DeepCheck::Passed(_) => {
            counts.passed += 1;
            true
        }
        DeepCheck::AwaitingDepth => {
            counts.waiting += 1;
            false
        }
        DeepCheck::Short(_) | DeepCheck::Unfilled => {
            counts.short += 1;
            false
        }
    }
}

pub(crate) fn decided(
    verdict: DeepCheck,
    five_level_passed: bool,
    counts: &mut DeepCounts,
) -> Option<PairEconomics> {
    match verdict {
        DeepCheck::Passed(economics) => {
            counts.passed += 1;
            Some(economics)
        }
        DeepCheck::AwaitingDepth => {
            if five_level_passed {
                counts.waiting += 1;
            }
            None
        }
        DeepCheck::Short(_) | DeepCheck::Unfilled => {
            if five_level_passed {
                counts.short += 1;
            }
            None
        }
    }
}

pub(crate) fn priced(
    pair: DeepPair,
    terms: DeepTerms<'_>,
    walked: [(Side, Money); BOX_LEGS],
) -> Option<PairEconomics> {
    let mut entry_charges = Money::ZERO;
    let mut exit_charge_estimate = Money::ZERO;
    for (side, turnover) in walked {
        entry_charges = entry_charges.add(LegCharges::of(terms.card, side, turnover)?.total)?;
        exit_charge_estimate = exit_charge_estimate
            .add(LegCharges::of(terms.card, side.reversed(), turnover)?.total)?;
    }
    let debit = net_debit(walked)?;
    let gross_edge = signed_payoff(pair.direction, pair.width_units, pair.quantity)?.sub(debit)?;
    let expected_net = expected_net(
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        terms.budgets,
    )?;
    Some(PairEconomics {
        debit,
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        expected_net,
    })
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/deep_stage.rs"]
mod tests;
