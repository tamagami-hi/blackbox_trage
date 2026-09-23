use std::sync::Arc;

use tokio::sync::mpsc;

use super::evaluator::Candidate;
use super::monitor::ExitSignal;
use crate::control::profiles::ExecutionSettings;
use crate::execution::orders::{
    BoxIdentity, Command, EntryOrder, EntryProposal, ExitOrder, MarginHold, ProposedLeg,
    ResidualBox, UnwindLeg, UnwindOrder,
};
use crate::execution::records::MarginBasis;
use crate::market_data::snapshot::{ContractQuote, EvaluationSnapshot};
use crate::strategy::box_math::{BOX_LEGS, EntryBudgets, Role, net_debit};
use crate::strategy::depth::{Side, walk};
use crate::strategy::fees::RateCard;
use crate::strategy::money::{Money, Price, Quantity};

pub(crate) struct Dispatch {
    pub(crate) commands: mpsc::Sender<Command>,
    pub(crate) execution: ExecutionSettings,
    pub(crate) budgets: EntryBudgets,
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
                limit: summary.limit_price(candidate.tick_size_units)?,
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
            },
            budgets: self.budgets,
            execution: self.execution,
            card: self.card,
            profile_revision: self.profile_revision,
        })
    }

    pub(super) fn exit(signal: &ExitSignal) -> ExitOrder {
        ExitOrder {
            intent: Arc::clone(&signal.intent),
            reason: signal.reason,
            closing: signal.closing,
            security_ids: signal.security_ids,
            quotes: signal.quotes,
            closing_credit: signal.closing_credit,
            exit_charge_estimate: signal.exit_charge_estimate,
            net_pnl: signal.net_pnl,
            realisable_net: signal.realisable_net,
        }
    }

    pub(super) fn send(&self, command: Command) -> bool {
        match self.commands.try_send(command) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(refused)) => {
                eprintln!(
                    "the executioner queue is full, so a {} command for {} was dropped",
                    refused.label(),
                    refused.key()
                );
                false
            }
            Err(mpsc::error::TrySendError::Closed(refused)) => {
                eprintln!(
                    "the executioner is gone, so a {} command for {} was dropped",
                    refused.label(),
                    refused.key()
                );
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
                        summary.limit_price(contract.terms.tick_size_units)?,
                        summary.turnover,
                    )
                }
                None => (touch_price(contract, side)?, Money::ZERO),
            };
            Some(UnwindLeg {
                role: Role::ORDER[at],
                side,
                security_id: residual.security_ids[at],
                quantity_units: units,
                limit,
                reference_turnover: turnover,
                depth: contract.depth,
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

    pub(super) const fn unwinds_without_asking(&self) -> bool {
        self.execution.immediate_partial_unwind
    }
}

fn touch_price(contract: &ContractQuote, side: Side) -> Option<Price> {
    let resting = match side {
        Side::Buy => contract.depth[0].ask,
        Side::Sell => contract.depth[0].bid,
    };
    Price::from_units(resting.price_units?)
}
