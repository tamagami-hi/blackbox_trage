use super::*;

fn at_ist(hour: i64, minute: i64, second: i64) -> i64 {
    20_720 * clock::SECONDS_PER_DAY + hour * 3600 + minute * 60 + second - clock::IST_OFFSET_SECONDS
}

#[test]
fn a_problem_reads_headline_then_facts_then_the_error_then_what_happens_next() {
    let text = Notice::problem(Topic::Login, "the Dhan login failed")
        .fact("attempts", 3)
        .error("HTTP 401 from generateConsent")
        .next("retrying in 5m")
        .render(at_ist(9, 2, 13));
    assert_eq!(
        text,
        "PROBLEM · login · 09:02:13 IST\n\
         the Dhan login failed\n\
         attempts: 3\n\
         error: HTTP 401 from generateConsent\n\
         next: retrying in 5m"
    );
}

#[test]
fn information_carries_no_alarm() {
    let text = Notice::info(Topic::Trade, "paper box opened").render(at_ist(10, 0, 0));
    assert_eq!(text, "trade · 10:00:00 IST\npaper box opened");
}
