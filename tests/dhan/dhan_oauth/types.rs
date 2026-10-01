use super::*;

#[test]
fn rejects_empty_or_unsafe_configuration() {
    assert!(Config::new("", "key", "secret").is_err());
    assert!(Config::new("123", "key\n", "secret").is_err());
    assert!(Config::new("123", "key", " ").is_err());
    assert!(Config::new("123", "key", "secret").is_ok());
}

#[test]
fn the_helper_reads_its_own_variables_and_never_the_trading_accounts() {
    assert_eq!(Account::Trading.variable("CLIENT_ID"), "DHAN_CLIENT_ID");
    assert_eq!(
        Account::Helper.variable("CLIENT_ID"),
        "HELPER_DHAN_CLIENT_ID"
    );
    assert_eq!(
        Account::Helper.variable("TOTP_SECRET"),
        "HELPER_DHAN_TOTP_SECRET"
    );
    assert_eq!(
        Account::Helper.variable("ACCOUNT_PIN"),
        "HELPER_DHAN_ACCOUNT_PIN"
    );
}
