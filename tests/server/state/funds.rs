use super::*;
use crate::dhan_api::funds::Funds;

#[test]
fn the_view_names_its_source_and_shows_the_broker_beside_the_authoritative_figure() {
    let state = FundState {
        funds: Some(Funds {
            available: Money::from_rupees(98_440),
            utilised: Some(Money::from_rupees(15_202)),
            sod_limit: None,
            collateral: None,
            receivable: None,
            blocked_payout: None,
            withdrawable: None,
        }),
        held_at_reconciliation: Some(Money::from_rupees(45_000)),
        reconciled_at_ms: Some(1_790_000_000_000),
        failure: None,
        reads: 1,
    };
    let paper = view_of(&state, Mode::Paper);
    assert!(paper.source.starts_with("paper"));
    assert_eq!(paper.available.as_deref(), Some("98440.00"));
    assert_eq!(paper.utilised.as_deref(), Some("15202.00"));
    assert_eq!(
        paper.authoritative, None,
        "paper does not use the broker's figure"
    );

    let live = view_of(&state, Mode::Live);
    assert_eq!(live.authoritative.as_deref(), Some("143440.00"));
}
