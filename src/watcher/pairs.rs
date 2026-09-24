use super::config::WatcherConfig;
use super::evaluator::PairEconomics;
use super::summaries::{Bundle, CALL_BUY, CALL_SELL, PUT_BUY, PUT_SELL, StrikeSummary};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::strategy::box_math::{BOX_LEGS, Direction, Role, expected_net, signed_payoff};
use crate::strategy::depth::SideSummary;
use crate::strategy::money::{Money, Quantity};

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
