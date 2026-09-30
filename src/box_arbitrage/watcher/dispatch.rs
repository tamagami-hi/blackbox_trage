use std::sync::Arc;

use super::evaluator::Candidate;
use super::monitor::ExitSignal;
use crate::box_arbitrage::execution::line::{CommandLine, Sent};
use crate::box_arbitrage::execution::orders::{
    BoxIdentity, Command, EntryOrder, EntryProposal, ExitOrder, MarginHold, ProposedLeg, Quoting,
    ResidualBox, UnwindLeg, UnwindOrder,
};
use crate::box_arbitrage::execution::plan::{exit_order_type, priced_limit};
use crate::box_arbitrage::execution::records::MarginBasis;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, ClosingLeg, Role, net_debit};
use crate::common::depth::walk;
use crate::common::fees::RateCard;
use crate::common::money::{Money, Quantity};
use crate::control::profiles::ExecutionSettings;
use crate::market_data::snapshot::EvaluationSnapshot;

pub(crate) struct Dispatch {
    pub(crate) commands: CommandLine,
    pub(crate) execution: ExecutionSettings,
    pub(crate) card: RateCard,
    pub(crate) profile_revision: Option<u64>,
}

impl Dispatch {
    pub(super) fn entry(
        &self,
        snapshot: &EvaluationSnapshot,
        candidate: &Candidate,
    ) -> Option<EntryOrder> {
        let legs: [Option<ProposedLeg>; BOX_LEGS] = std::array::from_fn(|at| {
            let summary = candidate.legs[at];
            Some(ProposedLeg {
                role: Role::ORDER[at],
                side: summary.side,
                security_id: candidate.contract_ids[at],
                limit: priced_limit(
                    summary.limit_price(candidate.tick_size_units)?,
                    summary.side,
                    self.execution.order_type,
                    self.execution.aggressive_limit_ticks,
                    candidate.tick_size_units,
                )?,
                reference_turnover: summary.turnover,
                depth: snapshot.contract(candidate.legs_at[at])?.depth,
            })
        });
        let legs = [legs[0]?, legs[1]?, legs[2]?, legs[3]?];
        Some(EntryOrder {
            proposal: EntryProposal {
                identity: BoxIdentity {
                    box_key: candidate.box_id(),
                    symbol: candidate.symbol.to_string(),
                    expiry: candidate.expiry.to_string(),
                    lower_strike_units: candidate.lower_strike_units,
                    upper_strike_units: candidate.upper_strike_units,
                    security_ids: candidate.contract_ids,
                    stock_option: candidate.stock_option,
                },
                direction: candidate.direction,
                quantity: candidate.quantity,
                width_units: candidate
                    .upper_strike_units
                    .checked_sub(candidate.lower_strike_units)?,
                legs,
                debit: candidate.economics.debit,
                gross_edge: candidate.economics.gross_edge,
                entry_charges: candidate.economics.entry_charges,
                exit_charge_estimate: candidate.economics.exit_charge_estimate,
                expected_net: candidate.economics.expected_net,
                rate_card_version: candidate.rate_card_version,
            },
            margin: MarginHold {
                amount: candidate.margin_required,
                basis: MarginBasis::Estimated,
                cached: candidate.margin_required,
                headroom: candidate.headroom,
                estimate: None,
            },
            budgets: candidate.budgets,
            execution: self.execution,
            card: self.card,
            profile_revision: self.profile_revision,
            tick_at: None,
            sources: None,
            quoting: Quoting {
                tick_size_units: candidate.tick_size_units,
                pricing: candidate.pricing,
                twenty_decided: candidate.twenty_decided,
                generation: snapshot.generation,
                book_revisions: candidate.legs_at.map(|at| {
                    snapshot
                        .contract(at)
                        .map_or(0, |contract| contract.book_revision)
                }),
            },
        })
    }

    pub(super) fn exit(&self, signal: &ExitSignal) -> ExitOrder {
        let order_type = exit_order_type(self.execution.order_type);
        let closing = std::array::from_fn(|at| {
            let leg = signal.closing[at];
            ClosingLeg {
                limit_price: priced_limit(
                    leg.limit_price,
                    leg.side,
                    order_type,
                    self.execution.aggressive_limit_ticks,
                    signal.tick_units[at],
                )
                .unwrap_or(leg.limit_price),
                ..leg
            }
        });
        ExitOrder {
            intent: Arc::clone(&signal.intent),
            reason: signal.reason,
            closing,
            security_ids: signal.security_ids,
            quotes: signal.quotes,
            closing_credit: signal.closing_credit,
            exit_charge_estimate: signal.exit_charge_estimate,
            net_pnl: signal.net_pnl,
            realisable_net: signal.realisable_net,
            card: self.card,
            order_type,
            aggressive_limit_ticks: self.execution.aggressive_limit_ticks,
            basis: signal.basis,
        }
    }

    pub(super) fn send(&self, command: Command) -> bool {
        let label = command.label();
        let key = command.key().to_owned();
        match self.commands.send(command) {
            Sent::Queued(_) => true,
            Sent::Full => {
                eprintln!(
                    "the executioner queue is full, so a {label} command for {key} was dropped"
                );
                false
            }
            Sent::Closed => {
                eprintln!("the executioner is gone, so a {label} command for {key} was dropped");
                false
            }
        }
    }
}

impl Dispatch {
    pub(super) fn unwind(
        &self,
        snapshot: &EvaluationSnapshot,
        residual: &ResidualBox,
        legs_at: [usize; BOX_LEGS],
    ) -> Option<UnwindOrder> {
        let legs: [Option<UnwindLeg>; BOX_LEGS] = std::array::from_fn(|at| {
            let contract = snapshot.contract(legs_at[at])?;
            let side = residual.opened_sides[at].reversed();
            let units = residual.residual_units[at];
            let (limit, turnover) = match Quantity::from_units(units) {
                Some(quantity) => {
                    let summary = walk(&contract.depth, side, quantity)?;
                    (
                        Some(summary.limit_price(contract.terms.tick_size_units)?),
                        summary.turnover,
                    )
                }
                None => (None, Money::ZERO),
            };
            Some(UnwindLeg {
                role: Role::ORDER[at],
                side,
                security_id: residual.security_ids[at],
                quantity_units: units,
                limit,
                reference_turnover: turnover,
                depth: contract.depth,
                tick_units: contract.terms.tick_size_units,
            })
        });
        let legs = [legs[0]?, legs[1]?, legs[2]?, legs[3]?];
        let reference_credit = net_debit(legs.iter().map(|leg| (leg.side, leg.reference_turnover)))
            .and_then(Money::negated)?;
        Some(UnwindOrder {
            intent: Arc::clone(&residual.intent),
            legs,
            reference_credit,
            card: self.card,
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/dispatch.rs"]
mod tests;
