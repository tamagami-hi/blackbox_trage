use serde::Serialize;

use super::{EngineState, rupee_string};
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::margin::funds::FundState;
use crate::common::money::Money;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct FundsView {
    pub(crate) source: &'static str,
    pub(crate) available: Option<String>,
    pub(crate) utilised: Option<String>,
    pub(crate) sod_limit: Option<String>,
    pub(crate) collateral: Option<String>,
    pub(crate) receivable: Option<String>,
    pub(crate) blocked_payout: Option<String>,
    pub(crate) withdrawable: Option<String>,
    pub(crate) held_at_reconciliation: Option<String>,
    pub(crate) authoritative: Option<String>,
    pub(crate) reconciled_at_ms: Option<i64>,
    pub(crate) failure: Option<String>,
    pub(crate) reads: u64,
}

fn rupees(amount: Option<Money>) -> Option<String> {
    amount.map(|found| rupee_string(found.units()))
}

pub(crate) fn view_of(state: &FundState, mode: Mode) -> FundsView {
    let funds = state.funds;
    FundsView {
        source: FundState::source(mode),
        available: rupees(funds.map(|found| found.available)),
        utilised: rupees(funds.and_then(|found| found.utilised)),
        sod_limit: rupees(funds.and_then(|found| found.sod_limit)),
        collateral: rupees(funds.and_then(|found| found.collateral)),
        receivable: rupees(funds.and_then(|found| found.receivable)),
        blocked_payout: rupees(funds.and_then(|found| found.blocked_payout)),
        withdrawable: rupees(funds.and_then(|found| found.withdrawable)),
        held_at_reconciliation: rupees(state.held_at_reconciliation),
        authoritative: rupees(state.account_available(mode)),
        reconciled_at_ms: state.reconciled_at_ms,
        failure: state.failure.clone(),
        reads: state.reads,
    }
}

impl EngineState {
    pub(crate) fn funds_reconciled(&self, state: &FundState, mode: Mode) {
        let view = view_of(state, mode);
        self.update(move |snapshot, _| snapshot.execution.funds = view.clone());
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/funds.rs"]
mod tests;
