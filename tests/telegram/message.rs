use super::*;

fn at_ist(hour: i64, minute: i64, second: i64) -> i64 {
    20_720 * clock::SECONDS_PER_DAY + hour * 3600 + minute * 60 + second - clock::IST_OFFSET_SECONDS
}

fn token_failed() -> Notice {
    Notice::problem(Topic::Token, "no Dhan token from the broker login service")
        .fact("attempts", 3)
        .error("HTTP 401 from the broker login service")
        .next("retrying in 5m")
}

#[test]
fn a_problem_reads_headline_then_facts_then_the_error_then_what_happens_next() {
    assert_eq!(
        token_failed().html(at_ist(9, 2, 13)),
        "🚨 <b>TOKEN · PROBLEM</b> · <i>09:02:13 IST</i>\n\
         <b>No Dhan token from the broker login service</b>\n\
         \n\
         • Attempts: <b>3</b>\n\
         \n\
         ⚠️ <b>Error</b>\n\
         <blockquote expandable>HTTP 401 from the broker login service</blockquote>\n\
         \n\
         ➡️ <i>Retrying in 5m</i>"
    );
}

#[test]
fn information_carries_its_topic_icon_and_no_alarm() {
    let text = Notice::info(Topic::Trade, "paper box opened").html(at_ist(10, 0, 0));
    assert_eq!(
        text,
        "💹 <b>TRADE</b> · <i>10:00:00 IST</i>\n<b>Paper box opened</b>"
    );
}

#[test]
fn every_value_is_escaped_so_an_error_cannot_break_the_markup() {
    let text = Notice::problem(Topic::Feed, "net < 0 & falling")
        .fact("book", "<empty>")
        .error("expected `>` & got EOF")
        .html(at_ist(9, 0, 0));
    assert!(text.contains("<b>Net &lt; 0 &amp; falling</b>"), "{text}");
    assert!(text.contains("• Book: <b>&lt;empty&gt;</b>"), "{text}");
    assert!(text.contains("expected `&gt;` &amp; got EOF"), "{text}");
    assert_eq!(
        crate::telegram::html::plain(&text).matches('<').count(),
        2,
        "only the two escaped characters survive as text"
    );
}

#[test]
fn the_console_keeps_the_plain_form_under_render() {
    assert_eq!(
        token_failed().render(at_ist(9, 2, 13)),
        "PROBLEM · token · 09:02:13 IST\n\
         no Dhan token from the broker login service\n\
         attempts: 3\n\
         error: HTTP 401 from the broker login service\n\
         next: retrying in 5m"
    );
}
