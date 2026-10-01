use super::*;

use crate::dhan::pacing::Choice;

#[test]
fn a_call_is_offered_to_every_account_that_holds_a_session() {
    assert_eq!(
        Lane::Quote.choice(true, true),
        Some(Choice::either(Bucket::Quote, Bucket::HelperQuote)),
        "with both logged in, the pacer picks whichever window is free"
    );
    assert_eq!(
        Lane::MarginEstimate.choice(true, false),
        Some(Choice::of(Bucket::NonTrading)),
        "without the helper every call goes from the trading account"
    );
    assert_eq!(
        Lane::Quote.choice(false, true),
        Some(Choice::of(Bucket::HelperQuote))
    );
    assert_eq!(Lane::Quote.choice(false, false), None);
}

#[test]
fn a_grant_names_the_account_whose_window_it_spent() {
    assert_eq!(account_of(Bucket::Quote), Account::Trading);
    assert_eq!(account_of(Bucket::NonTrading), Account::Trading);
    assert_eq!(account_of(Bucket::HelperQuote), Account::Helper);
    assert_eq!(account_of(Bucket::HelperNonTrading), Account::Helper);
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
