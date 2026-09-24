use std::sync::Arc;

use super::config::WatcherConfig;
use super::monitor::ExitSignal;
use super::pairs::{pair_contract_ids, pair_leg_indices, pair_legs, price_pair};
use super::summaries::{Arm, StrikeSummary, summarise};
use crate::control::profiles::Duplication;
use crate::execution::line::InFlight;
use crate::execution::orders::Exposure;
use crate::margin::admission::{Blocked, Headroom, Reservations, admit};
use crate::margin::budget::Budget;
use crate::margin::cache::{MarginCache, MarginKey};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::box_math::{BOX_LEGS, Direction};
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
    pub(crate) stock_option: bool,
    pub(crate) rate_card_version: RateCardVersion,
}

impl Candidate {
    pub(crate) fn box_id(&self) -> String {
        box_key(
            &self.symbol,
            &self.expiry,
            self.lower_strike_units,
            self.upper_strike_units,
            self.direction,
        )
    }
}

pub(crate) fn box_key(
    symbol: &str,
    expiry: &str,
    lower_strike_units: i64,
    upper_strike_units: i64,
    direction: Direction,
) -> String {
    format!(
        "{symbol}|{expiry}|{lower_strike_units}|{upper_strike_units}|{}",
        direction.label()
    )
}

pub(crate) const MAX_MISSED_PER_PASS: usize = 16;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MissedBox {
    pub(crate) box_id: String,
    pub(crate) touch_net: Money,
    pub(crate) depth_net: Option<Money>,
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
    pub(crate) missed: Vec<MissedBox>,
    pub(crate) signalled_us: Vec<u64>,
    pub(crate) newest_update_age_us: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct Scratch {
    touch: Vec<StrikeSummary>,
    depth: Vec<StrikeSummary>,
    touch_qualified: Vec<Option<Money>>,
}

#[derive(Debug)]
pub(crate) struct AdmissionState<'state> {
    pub(crate) margin: &'state mut MarginCache,
    pub(crate) committed: &'state Reservations,
    pub(crate) budget: &'state Budget,
    pub(crate) in_flight: &'state InFlight,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DuplicationCounts {
    pub(crate) already_live: usize,
    pub(crate) in_flight: usize,
    pub(crate) underlying_held: usize,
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
    let mut headroom = Headroom::of(admission.budget, admission.committed)
        .less_in_flight(admission.in_flight.margin);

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
        scratch.touch_qualified.clear();
        for (arm, summaries, counts) in [
            (Arm::TouchOnly, &scratch.touch, &mut outcome.touch),
            (Arm::DepthAware, &scratch.depth, &mut outcome.depth),
        ] {
            let mut position = 0;
            for (at, lower) in summaries.iter().enumerate() {
                for upper in summaries.iter().skip(at + 1) {
                    for direction in &directions {
                        let priced = price_pair(lower, upper, *direction, quantity, config);
                        let net = priced.map(|economics| economics.expected_net);
                        counts.consider(net, config.budgets.entry_gate);
                        let qualified = net.filter(|net| *net >= config.budgets.entry_gate);
                        match arm {
                            Arm::TouchOnly => scratch.touch_qualified.push(qualified),
                            Arm::DepthAware => {
                                if let Some(Some(touch_net)) =
                                    scratch.touch_qualified.get(position).copied()
                                    && qualified.is_none()
                                    && outcome.missed.len() < MAX_MISSED_PER_PASS
                                {
                                    outcome.missed.push(MissedBox {
                                        box_id: box_key(
                                            &underlying.symbol,
                                            &underlying.expiry,
                                            lower.strike_units,
                                            upper.strike_units,
                                            *direction,
                                        ),
                                        touch_net,
                                        depth_net: net,
                                    });
                                }
                            }
                        }
                        position += 1;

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
                            stock_option: underlying.stock_option,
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
            let box_id = proposal.box_id();
            let one_per_underlying = config.duplication == Duplication::HighestExpectedNet;
            let underlying_held = live.holds_underlying(&proposal.symbol)
                || admission.in_flight.holds_underlying(&proposal.symbol);
            if live.is_live(&box_id) {
                outcome.duplication.already_live += 1;
            } else if admission.in_flight.holds_entry(&box_id) {
                outcome.duplication.in_flight += 1;
            } else if one_per_underlying && underlying_held {
                outcome.duplication.underlying_held += 1;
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

#[cfg(test)]
#[path = "../../tests/watcher/evaluator.rs"]
mod tests;
