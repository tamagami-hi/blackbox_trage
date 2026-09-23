use std::sync::Arc;

use super::config::WatcherConfig;
use super::monitor::ExitSignal;
use super::summaries::{
    Arm, Bundle, CALL_BUY, CALL_SELL, PUT_BUY, PUT_SELL, StrikeSummary, summarise,
};
use crate::execution::orders::Exposure;
use crate::margin::admission::{Blocked, Headroom, Reservations, admit};
use crate::margin::budget::Budget;
use crate::margin::cache::{MarginCache, MarginKey};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::box_math::{BOX_LEGS, Direction, Role, expected_net, signed_payoff};
use crate::strategy::depth::SideSummary;
use crate::strategy::fees::RateCardVersion;
use crate::strategy::money::{Money, Quantity};
use crate::strategy::selector::ScanPlan;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ArmCounts {
    pub(crate) evaluated: usize,
    pub(crate) unpriced: usize,
    pub(crate) qualified: usize,
    pub(crate) best_net_units: Option<i128>,
}

impl ArmCounts {
    fn consider(&mut self, net: Option<Money>, gate: Money) {
        let Some(net) = net else {
            self.unpriced += 1;
            return;
        };
        self.evaluated += 1;
        if net >= gate {
            self.qualified += 1;
        }
        self.best_net_units = Some(
            self.best_net_units
                .map_or(net.units(), |best| best.max(net.units())),
        );
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PairEconomics {
    pub(crate) debit: Money,
    pub(crate) gross_edge: Money,
    pub(crate) entry_charges: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) expected_net: Money,
}

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(crate) margin_required: Money,
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) direction: Direction,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) quantity: Quantity,
    pub(crate) economics: PairEconomics,
    pub(crate) legs: [SideSummary; BOX_LEGS],
    pub(crate) contract_ids: [i32; BOX_LEGS],
    pub(crate) legs_at: [usize; BOX_LEGS],
    pub(crate) tick_size_units: i64,
    pub(crate) rate_card_version: RateCardVersion,
}

impl Candidate {
    pub(crate) fn box_id(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.symbol,
            self.expiry,
            self.lower_strike_units,
            self.upper_strike_units,
            self.direction.label()
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct AdmissionCounts {
    pub(crate) admitted: usize,
    pub(crate) margin_unknown: usize,
    pub(crate) margin_pending: usize,
    pub(crate) insufficient_headroom: usize,
    pub(crate) no_authoritative_budget: usize,
    pub(crate) entries_stopped: bool,
}

impl AdmissionCounts {
    fn record(&mut self, blocked: Blocked) {
        match blocked {
            Blocked::MarginUnknown => self.margin_unknown += 1,
            Blocked::MarginPending => self.margin_pending += 1,
            Blocked::InsufficientHeadroom => self.insufficient_headroom += 1,
            Blocked::NoAuthoritativeBudget => self.no_authoritative_budget += 1,
        }
        if blocked.stops_all_entries() {
            self.entries_stopped = true;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Evaluation {
    pub(crate) snapshot_sequence: u64,
    pub(crate) generation: u32,
    pub(crate) touch: ArmCounts,
    pub(crate) depth: ArmCounts,
    pub(crate) proposals: Vec<Candidate>,
    pub(crate) admission: AdmissionCounts,
    pub(crate) duplication: DuplicationCounts,
    pub(crate) reserved_this_pass: Money,
    pub(crate) exits: Vec<ExitSignal>,
    pub(crate) newest_update_age_us: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct Scratch {
    touch: Vec<StrikeSummary>,
    depth: Vec<StrikeSummary>,
}

#[derive(Debug)]
pub(crate) struct AdmissionState<'state> {
    pub(crate) margin: &'state mut MarginCache,
    pub(crate) committed: &'state Reservations,
    pub(crate) budget: &'state Budget,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DuplicationCounts {
    pub(crate) already_live: usize,
}

pub(crate) fn evaluate(
    snapshot: &EvaluationSnapshot,
    plan: &ScanPlan,
    config: &WatcherConfig,
    scratch: &mut Scratch,
    admission: &mut AdmissionState,
    live: &Exposure,
    now_us: u64,
) -> Evaluation {
    let authorising = config.authorising_arm();
    let mut outcome = Evaluation {
        snapshot_sequence: snapshot.sequence,
        generation: snapshot.generation,
        newest_update_age_us: snapshot
            .newest_update_us
            .map(|at| now_us.saturating_sub(at)),
        ..Evaluation::default()
    };

    let directions = config.directions();
    if directions.is_empty() {
        return outcome;
    }
    let mut headroom = Headroom::of(admission.budget, admission.committed);

    for window in &plan.windows {
        let Some(underlying) = snapshot.underlyings.get(window.underlying) else {
            continue;
        };
        let Some(quantity) = Quantity::from_lots(underlying.lot_size, config.lot_multiplier) else {
            continue;
        };

        scratch.touch.clear();
        scratch.depth.clear();
        for slot in &window.strikes {
            scratch.touch.push(summarise(
                snapshot,
                *slot,
                Arm::TouchOnly,
                quantity,
                &config.card,
            ));
            scratch.depth.push(summarise(
                snapshot,
                *slot,
                Arm::DepthAware,
                quantity,
                &config.card,
            ));
        }

        let mut best: Option<(Candidate, Money)> = None;
        for (arm, summaries, counts) in [
            (Arm::TouchOnly, &scratch.touch, &mut outcome.touch),
            (Arm::DepthAware, &scratch.depth, &mut outcome.depth),
        ] {
            for (at, lower) in summaries.iter().enumerate() {
                for upper in summaries.iter().skip(at + 1) {
                    for direction in &directions {
                        let priced = price_pair(lower, upper, *direction, quantity, config);
                        counts.consider(
                            priced.map(|economics| economics.expected_net),
                            config.budgets.entry_gate,
                        );

                        if arm != authorising {
                            continue;
                        }
                        let Some(economics) = priced else { continue };
                        if economics.expected_net < config.budgets.entry_gate {
                            continue;
                        }
                        if outcome.admission.entries_stopped {
                            continue;
                        }
                        let Some(legs) = pair_legs(lower, upper, *direction) else {
                            continue;
                        };
                        let Some(contract_ids) =
                            pair_contract_ids(snapshot, lower, upper, *direction)
                        else {
                            continue;
                        };
                        let legs_at = pair_leg_indices(lower, upper);
                        let Some(tick_size_units) = snapshot
                            .contract(legs_at[0])
                            .map(|contract| contract.terms.tick_size_units)
                        else {
                            continue;
                        };
                        let key = MarginKey {
                            contract_ids,
                            direction: *direction,
                            quantity: quantity.units(),
                            product: config.product,
                            limit_units: [
                                legs[0].worst_price.units(),
                                legs[1].worst_price.units(),
                                legs[2].worst_price.units(),
                                legs[3].worst_price.units(),
                            ],
                            universe_version: snapshot.universe_version,
                        };
                        let required = match admit(admission.margin, &headroom, key) {
                            Ok(required) => required,
                            Err(blocked) => {
                                outcome.admission.record(blocked);
                                continue;
                            }
                        };
                        let candidate = Candidate {
                            margin_required: required,
                            symbol: Arc::clone(&underlying.symbol),
                            expiry: Arc::clone(&underlying.expiry),
                            direction: *direction,
                            lower_strike_units: lower.strike_units,
                            upper_strike_units: upper.strike_units,
                            quantity,
                            economics,
                            legs,
                            contract_ids,
                            legs_at,
                            tick_size_units,
                            rate_card_version: config.card.version,
                        };
                        if best
                            .as_ref()
                            .is_none_or(|(current, _)| better(&candidate, current))
                        {
                            best = Some((candidate, required));
                        }
                    }
                }
            }
        }

        if let Some((proposal, required)) = best {
            if live.is_live(&proposal.box_id()) {
                outcome.duplication.already_live += 1;
            } else if headroom.reserve_for_proposal(required) {
                outcome.admission.admitted += 1;
                outcome.proposals.push(proposal);
            } else {
                outcome.admission.record(Blocked::InsufficientHeadroom);
            }
        }
    }

    outcome.reserved_this_pass = headroom.reserved_this_pass();
    outcome
}

fn better(candidate: &Candidate, current: &Candidate) -> bool {
    match candidate
        .economics
        .expected_net
        .cmp(&current.economics.expected_net)
    {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => {
            (candidate.lower_strike_units, candidate.upper_strike_units)
                < (current.lower_strike_units, current.upper_strike_units)
        }
    }
}

pub(crate) fn price_pair(
    lower: &StrikeSummary,
    upper: &StrikeSummary,
    direction: Direction,
    quantity: Quantity,
    config: &WatcherConfig,
) -> Option<PairEconomics> {
    let low = lower.bundle?;
    let high = upper.bundle?;
    let (debit, entry_charges, exit_charge_estimate) = fold_pair(&low, &high, direction)?;
    let width_units = upper.strike_units.checked_sub(lower.strike_units)?;
    let gross_edge = signed_payoff(direction, width_units, quantity)?.sub(debit)?;
    let expected_net = expected_net(
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        &config.budgets,
    )?;
    Some(PairEconomics {
        debit,
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        expected_net,
    })
}

fn fold_pair(
    lower: &Bundle,
    upper: &Bundle,
    direction: Direction,
) -> Option<(Money, Money, Money)> {
    match direction {
        Direction::Long => Some((
            lower.a_debit.add(upper.b_debit)?,
            lower.a_entry_charges.add(upper.b_entry_charges)?,
            lower.a_exit_charges.add(upper.b_exit_charges)?,
        )),
        Direction::Short => Some((
            lower.b_debit.add(upper.a_debit)?,
            lower.b_entry_charges.add(upper.a_entry_charges)?,
            lower.b_exit_charges.add(upper.a_exit_charges)?,
        )),
    }
}

pub(crate) fn pair_contract_ids(
    snapshot: &EvaluationSnapshot,
    lower: &StrikeSummary,
    upper: &StrikeSummary,
    direction: Direction,
) -> Option<[i32; BOX_LEGS]> {
    let id = |at: usize| snapshot.contract(at).map(|contract| contract.security_id);
    let (lower_call, lower_put, upper_call, upper_put) =
        (lower.call, lower.put, upper.call, upper.put);
    match direction {
        Direction::Long | Direction::Short => Some([
            id(lower_call)?,
            id(upper_call)?,
            id(upper_put)?,
            id(lower_put)?,
        ]),
    }
}

pub(crate) const fn pair_leg_indices(
    lower: &StrikeSummary,
    upper: &StrikeSummary,
) -> [usize; BOX_LEGS] {
    [lower.call, upper.call, upper.put, lower.put]
}

pub(crate) fn pair_legs(
    lower: &StrikeSummary,
    upper: &StrikeSummary,
    direction: Direction,
) -> Option<[SideSummary; BOX_LEGS]> {
    let low = lower.sides?;
    let high = upper.sides?;
    let pick = |role: Role| {
        let (from_upper, at) = match (role, direction) {
            (Role::LowerCall, Direction::Long) => (false, CALL_BUY),
            (Role::LowerCall, Direction::Short) => (false, CALL_SELL),
            (Role::UpperCall, Direction::Long) => (true, CALL_SELL),
            (Role::UpperCall, Direction::Short) => (true, CALL_BUY),
            (Role::UpperPut, Direction::Long) => (true, PUT_BUY),
            (Role::UpperPut, Direction::Short) => (true, PUT_SELL),
            (Role::LowerPut, Direction::Long) => (false, PUT_SELL),
            (Role::LowerPut, Direction::Short) => (false, PUT_BUY),
        };
        if from_upper { high[at] } else { low[at] }
    };
    Some([
        pick(Role::LowerCall),
        pick(Role::UpperCall),
        pick(Role::UpperPut),
        pick(Role::LowerPut),
    ])
}

#[cfg(test)]
#[path = "../../tests/watcher/evaluator.rs"]
mod tests;
