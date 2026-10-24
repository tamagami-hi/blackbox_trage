use super::*;

#[test]
fn quotes_and_margin_estimates_go_through_their_own_categories() {
    assert_eq!(Lane::Quote.bucket(), Bucket::Quote);
    assert_eq!(Lane::MarginEstimate.bucket(), Bucket::NonTrading);
}

#[test]
fn the_quote_poll_runs_once_a_window() {
    assert_eq!(poll_every(), Duration::from_millis(1_200));
}
