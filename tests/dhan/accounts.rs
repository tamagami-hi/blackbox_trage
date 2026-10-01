use super::*;

#[test]
fn turns_alternate_between_the_accounts_only_while_the_helper_is_ready() {
    let with_helper: Vec<Account> = (0..4).map(|turn| account_for(turn, true)).collect();
    assert_eq!(
        with_helper,
        vec![
            Account::Trading,
            Account::Helper,
            Account::Trading,
            Account::Helper
        ],
        "one call from each account in turn"
    );
    assert!(
        (0..4).all(|turn| account_for(turn, false) == Account::Trading),
        "without the helper every call goes from the trading account"
    );
}

#[test]
fn each_account_has_its_own_quote_and_margin_windows() {
    assert_eq!(Lane::Quote.bucket(Account::Trading), Bucket::Quote);
    assert_eq!(Lane::Quote.bucket(Account::Helper), Bucket::HelperQuote);
    assert_eq!(
        Lane::MarginEstimate.bucket(Account::Helper),
        Bucket::HelperNonTrading
    );
}

#[test]
fn the_quote_poll_runs_once_a_window_per_account() {
    assert_eq!(poll_every(), Duration::from_millis(1_200));
}
