use super::*;
use crate::market::clock::{IST_OFFSET_SECONDS, SECONDS_PER_DAY, day_number_of};

fn at(date: &str, hour: i64, minute: i64) -> i64 {
    day_number_of(date).unwrap() * SECONDS_PER_DAY - IST_OFFSET_SECONDS + hour * 3600 + minute * 60
}

#[test]
fn a_token_minted_today_is_reused_all_day() {
    let morning = at("2026-10-23", 8, 31);
    assert_eq!(plan(Some(morning), at("2026-10-23", 14, 0)), Plan::Reuse);
    assert_eq!(plan(Some(morning), at("2026-10-23", 23, 59)), Plan::Reuse);
}

#[test]
fn every_day_the_fetch_waits_for_08_30_and_never_reuses_yesterdays_token() {
    let yesterday = at("2026-10-22", 8, 31);
    assert_eq!(
        plan(Some(yesterday), at("2026-10-23", 7, 0)),
        Plan::WaitThenFetch(90 * 60),
        "yesterday's token is not today's, however long it has left"
    );
    assert_eq!(plan(None, at("2026-10-23", 8, 29)), Plan::WaitThenFetch(60));
    assert_eq!(plan(None, at("2026-10-23", 8, 30)), Plan::Fetch);
    assert_eq!(plan(Some(yesterday), at("2026-10-23", 11, 0)), Plan::Fetch);
}
