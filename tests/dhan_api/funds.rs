use super::*;

const DOCUMENTED: &str = r#"{
    "dhanClientId": "1000000009",
    "availabelBalance": 98440.0,
    "sodLimit": 113642,
    "collateralAmount": 0.0,
    "receiveableAmount": 0.0,
    "utilizedAmount": 15202.5,
    "blockedPayoutAmount": 0.0,
    "withdrawableBalance": 98310.0
}"#;

#[test]
fn the_documented_fund_limits_read_as_exact_money_under_dhans_spelling() {
    let funds = read_funds(200, DOCUMENTED).expect("the documented reply reads");
    assert_eq!(funds.available, Money::from_rupees(98_440));
    assert_eq!(funds.utilised, Some(Money::from_paise(1_520_250)));
    assert_eq!(funds.sod_limit, Some(Money::from_rupees(113_642)));
    assert_eq!(funds.collateral, Some(Money::ZERO));
    assert_eq!(funds.receivable, Some(Money::ZERO));
    assert_eq!(funds.blocked_payout, Some(Money::ZERO));
    assert_eq!(funds.withdrawable, Some(Money::from_rupees(98_310)));
}

#[test]
fn a_negative_balance_reads_as_negative_and_the_plain_spelling_is_accepted() {
    let funds = read_funds(200, r#"{"availableBalance": "-1250.75"}"#).expect("reads");
    assert_eq!(funds.available, Money::from_paise(-125_075));
    assert_eq!(funds.utilised, None, "absent is unknown, never zero");
}

#[test]
fn nothing_without_an_available_balance_or_a_success_is_ever_a_fund_state() {
    for (status, body) in [
        (200, r#"{"utilizedAmount": 1}"#),
        (200, r#"{"availabelBalance": "lots"}"#),
        (200, "not json"),
        (401, r#"{"availabelBalance": 1}"#),
        (500, r#"{"errorMessage":"try again"}"#),
    ] {
        assert!(
            read_funds(status, body).is_err(),
            "HTTP {status} {body:?} must not rebase anything"
        );
    }
}
