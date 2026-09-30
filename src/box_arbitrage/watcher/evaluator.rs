use std::sync::Arc;

use super::config::WatcherConfig;
use super::deep_stage::{DeepCheck, DeepPair, DeepTerms, StageTwo, confirmed, decided, deep_check};
use super::duplication::{Deferred, Picks, Taken, settle_best, settle_every};
use super::pairs::{pair_contract_ids, pair_leg_indices, pair_legs, price_pair};
use super::summaries::{Arm, StrikeSummary, summarise};
use super::watchlist::{NearList, nearness};
use crate::box_arbitrage::execution::line::InFlight;
use crate::box_arbitrage::execution::orders::{Exposure, Pricing};
use crate::box_arbitrage::margin::admission::{Headroom, MarginRead, Reservations};
use crate::box_arbitrage::margin::budget::Budget;
use crate::box_arbitrage::margin::filter::WindowGate;
use crate::box_arbitrage::strategy::selector::ScanPlan;
use crate::common::money::{Money, Quantity};
use crate::control::profiles::Duplication;
use crate::market_data::snapshot::EvaluationSnapshot;

pub(crate) use super::outcome::*;

#[derive(Debug, Default)]
pub(crate) struct Scratch {
    touch: Vec<StrikeSummary>,
    depth: Vec<StrikeSummary>,
    touch_qualified: Vec<Option<Money>>,
}

#[derive(Debug)]
pub(crate) struct AdmissionState<'state> {
    pub(crate) margin: MarginRead<'state>,
    pub(crate) committed: &'state Reservations,
    pub(crate) budget: &'state Budget,
    pub(crate) in_flight: &'state InFlight,
    pub(crate) now_ms: i64,
    pub(crate) watched_boxes: usize,
}

pub(crate) fn evaluate(
    snapshot: &EvaluationSnapshot,
    plan: &ScanPlan,
    config: &WatcherConfig,
    scratch: &mut Scratch,
    admission: &mut AdmissionState,
    live: &Exposure,
) -> Evaluation {
    let authorising = config.authorising_arm();
    let mut outcome = Evaluation {
        snapshot_sequence: snapshot.sequence,
        generation: snapshot.generation,
        ..Evaluation::default()
    };

    let directions = config.directions();
    if directions.is_empty() {
        return outcome;
    }
    let mut headroom = Headroom::of(admission.budget, admission.committed)
        .less_in_flight(admission.in_flight.margin);
    let mut qualifying: Vec<WatchBox> = Vec::new();
    let mut near = NearList::default();
    let taken = Taken::of(config.duplication, live, admission.in_flight);
    let mut deferred: Vec<Deferred> = Vec::new();

    for window in &plan.windows {
        let Some(underlying) = snapshot.underlyings.get(window.underlying) else {
            continue;
        };
        let Some(quantity) = Quantity::from_lots(underlying.lot_size, config.lot_multiplier) else {
            continue;
        };
        let Some(budgets) = config.budgets_at(quantity) else {
            continue;
        };
        let gate = WindowGate::of(
            window,
            underlying,
            &admission.margin,
            &headroom,
            &directions,
            config.product,
            quantity.units(),
        );

        scratch.touch.clear();
        scratch.depth.clear();
        for slot in &window.strikes {
            scratch.touch.push(summarise(
                snapshot,
                *slot,
                Arm::TouchOnly,
                quantity,
                &config.card,
                config.depth_pad_percent,
            ));
            let depth = summarise(
                snapshot,
                *slot,
                Arm::DepthAware,
                quantity,
                &config.card,
                config.depth_pad_percent,
            );
            if depth.thinned {
                outcome.depth.thinned += 1;
            }
            scratch.depth.push(depth);
        }

        let mut picks = Picks::of(config.duplication);
        let mut found: Option<Detection> = None;
        let mut nearest: Option<Detection> = None;
        let mut deep = DeepCounts::default();
        let refuted_before = outcome.duplication.refuted;
        scratch.touch_qualified.clear();
        for (arm, summaries, counts) in [
            (Arm::TouchOnly, &scratch.touch, &mut outcome.touch),
            (Arm::DepthAware, &scratch.depth, &mut outcome.depth),
        ] {
            let mut position = 0;
            for (at, lower) in summaries.iter().enumerate() {
                for upper in summaries.iter().skip(at + 1) {
                    for direction in &directions {
                        if taken.holds(
                            &underlying.symbol,
                            &underlying.expiry,
                            lower.strike_units,
                            upper.strike_units,
                        ) {
                            if arm == authorising {
                                outcome.duplication.pair_taken += 1;
                            }
                            if arm == Arm::TouchOnly {
                                scratch.touch_qualified.push(None);
                            }
                            position += 1;
                            continue;
                        }
                        let required = match gate.verdict(
                            lower.strike_units,
                            upper.strike_units,
                            *direction,
                        ) {
                            Ok(required) => required,
                            Err(blocked) => {
                                if arm == authorising {
                                    outcome.admission.record(blocked);
                                }
                                if arm == Arm::TouchOnly {
                                    scratch.touch_qualified.push(None);
                                }
                                position += 1;
                                continue;
                            }
                        };
                        let priced = price_pair(lower, upper, *direction, quantity, &budgets);
                        let sighting = Sighting {
                            underlying,
                            lower_strike_units: lower.strike_units,
                            upper_strike_units: upper.strike_units,
                            direction: *direction,
                            quantity,
                            entry_gate: budgets.entry_gate,
                        };
                        let net = priced.map(|economics| economics.expected_net);
                        counts.consider(net, budgets.entry_gate);
                        let qualified = net.filter(|net| *net >= budgets.entry_gate);
                        if arm == authorising
                            && qualified.is_some()
                            && let Some(economics) = priced
                        {
                            note_found(&mut found, &sighting, &economics, required);
                        }
                        if arm == authorising
                            && qualified.is_none()
                            && let Some(economics) = priced
                            && let Some(watch) = config.near
                            && let Some(nearness_bp) =
                                nearness(economics.expected_net, budgets.entry_gate, watch.percent)
                            && let Some(contract_ids) =
                                pair_contract_ids(snapshot, lower, upper, *direction)
                        {
                            near.offer(WatchBox {
                                contract_ids,
                                rank: WatchRank::Near { nearness_bp },
                                ask: WatchAsk {
                                    direction: *direction,
                                    width_units: upper.strike_units - lower.strike_units,
                                    quantity,
                                    budgets,
                                    legs_at: pair_leg_indices(lower, upper),
                                    pricing: pricing_of(authorising, config.depth_pad_percent),
                                },
                            });
                            if nearest
                                .as_ref()
                                .is_none_or(|held| economics.expected_net > held.best_net)
                            {
                                nearest = Some(Detection::of(
                                    &sighting,
                                    &economics,
                                    required,
                                    Qualifying::Near,
                                ));
                            }
                        }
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

                        if arm != authorising || outcome.admission.entries_stopped {
                            continue;
                        }
                        let legs_at = pair_leg_indices(lower, upper);
                        let pair = DeepPair {
                            legs_at,
                            direction: *direction,
                            width_units: upper.strike_units - lower.strike_units,
                            quantity,
                        };
                        let terms = DeepTerms {
                            card: &config.card,
                            pad_percent: config.depth_pad_percent,
                            budgets: &budgets,
                        };
                        let five_level = qualified.and(priced);
                        let verdict = (config.stage_two == StageTwo::Decides)
                            .then(|| deep_check(snapshot, pair, terms));
                        let deep_only =
                            five_level.is_none() && matches!(verdict, Some(DeepCheck::Passed(_)));
                        if five_level.is_none() && !deep_only {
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
                        let revisions = legs_at.map(|at| {
                            snapshot
                                .contract(at)
                                .map_or(0, |contract| contract.book_revision)
                        });
                        if live.refutes(
                            contract_ids,
                            *direction,
                            snapshot.generation,
                            revisions,
                            admission.now_ms,
                        ) {
                            outcome.duplication.refuted += 1;
                            continue;
                        }
                        qualifying.push(WatchBox {
                            contract_ids,
                            rank: WatchRank::Qualifying,
                            ask: WatchAsk {
                                direction: *direction,
                                width_units: pair.width_units,
                                quantity,
                                budgets,
                                legs_at,
                                pricing: pricing_of(authorising, config.depth_pad_percent),
                            },
                        });
                        let authorised = match (config.stage_two, verdict) {
                            (StageTwo::Decides, Some(verdict)) => {
                                decided(verdict, five_level.is_some(), &mut deep)
                            }
                            (StageTwo::Confirms, _) => {
                                five_level.filter(|_| confirmed(snapshot, pair, terms, &mut deep))
                            }
                            _ => five_level,
                        };
                        let Some(economics) = authorised else {
                            continue;
                        };
                        if deep_only {
                            note_found(&mut found, &sighting, &economics, required);
                        }
                        let Some(tick_size_units) = snapshot
                            .contract(legs_at[0])
                            .map(|contract| contract.terms.tick_size_units)
                        else {
                            continue;
                        };
                        let candidate = Candidate {
                            margin_required: required,
                            headroom: None,
                            symbol: Arc::clone(&underlying.symbol),
                            expiry: Arc::clone(&underlying.expiry),
                            direction: *direction,
                            lower_strike_units: lower.strike_units,
                            upper_strike_units: upper.strike_units,
                            quantity,
                            budgets,
                            economics,
                            legs,
                            contract_ids,
                            legs_at,
                            tick_size_units,
                            stock_option: underlying.stock_option,
                            rate_card_version: config.card.version,
                            pricing: pricing_of(authorising, config.depth_pad_percent),
                            twenty_decided: config.stage_two == StageTwo::Decides,
                        };
                        picks.offer(candidate, required);
                    }
                }
            }
        }

        let mut picked = picks.into_held();
        let status = if picked.is_empty() {
            if outcome.duplication.refuted > refuted_before {
                Qualifying::Refuted
            } else if deep.waiting > 0 {
                Qualifying::AwaitingDepth
            } else if deep.short > 0 {
                Qualifying::ShortAtDepth
            } else {
                Qualifying::EntriesStopped
            }
        } else if config.duplication == Duplication::MultiplePerUnderlying {
            let detection = outcome.detected.len();
            deferred.extend(picked.into_iter().map(|(candidate, required)| Deferred {
                candidate,
                required,
                detection,
            }));
            Qualifying::Proposed
        } else {
            let (proposal, required) = picked.swap_remove(0);
            settle_best(
                &mut outcome,
                &mut headroom,
                (live, admission.in_flight),
                found.as_mut(),
                (proposal, required),
            )
        };

        outcome.deep.passed += deep.passed;
        outcome.deep.waiting += deep.waiting;
        outcome.deep.short += deep.short;
        match (found, nearest) {
            (Some(mut seen), _) => {
                seen.status = status;
                outcome.detected.push(seen);
            }
            (None, Some(close)) => outcome.detected.push(close),
            (None, None) => {}
        }
    }

    if !deferred.is_empty() {
        settle_every(&mut outcome, &mut headroom, deferred);
    }
    qualifying.dedup_by_key(|held| held.contract_ids);
    qualifying.truncate(admission.watched_boxes);
    let room = admission.watched_boxes.saturating_sub(qualifying.len());
    qualifying.extend(near.ranked().into_iter().take(room));
    outcome.watch = qualifying;
    outcome.reserved_this_pass = headroom.reserved_this_pass();
    outcome
}

const fn pricing_of(arm: Arm, pad_percent: u32) -> Pricing {
    match arm {
        Arm::TouchOnly => Pricing::Touch,
        Arm::DepthAware => Pricing::Depth { pad_percent },
    }
}

fn note_found(
    found: &mut Option<Detection>,
    sighting: &Sighting<'_>,
    economics: &PairEconomics,
    required: Money,
) {
    let seen = found.get_or_insert_with(|| {
        Detection::of(sighting, economics, required, Qualifying::EntriesStopped)
    });
    seen.qualified += 1;
    if economics.expected_net > seen.best_net {
        seen.best_net = economics.expected_net;
        seen.gross_edge = economics.gross_edge;
        seen.margin_required = required;
        seen.lower_strike_units = sighting.lower_strike_units;
        seen.upper_strike_units = sighting.upper_strike_units;
        seen.direction = sighting.direction;
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/evaluator.rs"]
mod tests;
