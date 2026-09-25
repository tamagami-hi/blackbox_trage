use super::*;
use crate::dhan_api::funds::Funds;

fn broker(available_rupees: i64) -> Funds {
    Funds {
        available: Money::from_rupees(available_rupees),
        utilised: Some(Money::from_rupees(15_000)),
        sod_limit: None,
        collateral: None,
        receivable: None,
        blocked_payout: None,
        withdrawable: None,
    }
}

#[test]
fn live_rebases_on_the_broker_plus_what_was_held_when_it_answered() {
    let state = FundState::default().reconciled(broker(98_000), Some(Money::from_rupees(45_000)));
    assert_eq!(
        state.account_available(Mode::Live),
        Some(Money::from_rupees(143_000)),
        "the broker's available already excludes the ₹45,000 our open box holds, and headroom \
         subtracts that reservation again, so it is added back once"
    );
    assert_eq!(
        state.account_available(Mode::Paper),
        None,
        "paper keeps today's behaviour"
    );
}

#[test]
fn a_failed_read_keeps_the_last_broker_figure_and_says_why() {
    let good = FundState::default().reconciled(broker(98_000), Some(Money::ZERO));
    let failed = good.failed("HTTP 500".to_owned());
    assert_eq!(failed.funds, good.funds);
    assert_eq!(failed.failure.as_deref(), Some("HTTP 500"));
    assert_eq!(failed.reads, 2);
    assert_eq!(
        FundState::default().account_available(Mode::Live),
        None,
        "never read is unknown, which admits nothing"
    );
}
