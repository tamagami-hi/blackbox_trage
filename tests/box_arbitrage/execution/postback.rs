use super::*;

#[test]
fn a_journal_line_holds_the_body_verbatim_and_is_one_line() {
    let body = r#"{"orderStatus":"TRADED","orderId":"112233"}"#;
    let entry = line(body, Some("1.2.3.4"), 1_700_000_000_000);

    assert!(entry.ends_with('\n'), "the journal is newline delimited");
    assert_eq!(entry.matches('\n').count(), 1);

    let parsed: serde_json::Value = serde_json::from_str(entry.trim_end()).unwrap();
    assert_eq!(
        parsed["body"], body,
        "the broker's body must survive byte for byte; anything else is not evidence"
    );
    assert_eq!(parsed["source"], "1.2.3.4");
    assert_eq!(parsed["bytes"], body.len());
    assert_eq!(parsed["received_at_ms"], 1_700_000_000_000i64);
}

#[test]
fn a_body_that_is_not_json_is_still_journalled() {
    let entry = line("not json at all", None, 1);
    let parsed: serde_json::Value = serde_json::from_str(entry.trim_end()).unwrap();
    assert_eq!(
        parsed["body"], "not json at all",
        "an unparseable postback is exactly the one worth keeping"
    );
    assert!(parsed["source"].is_null());
}

#[test]
fn a_body_containing_newlines_cannot_break_the_line_format() {
    let entry = line("{\"a\":1}\n{\"b\":2}", None, 1);
    assert_eq!(
        entry.matches('\n').count(),
        1,
        "an embedded newline must be escaped, or one postback would read as two records"
    );
    let parsed: serde_json::Value = serde_json::from_str(entry.trim_end()).unwrap();
    assert_eq!(parsed["body"], "{\"a\":1}\n{\"b\":2}");
}

#[test]
fn the_journal_is_named_per_trading_day_under_the_runtime_home() {
    let path = journal_path("2026-09-18");
    assert!(path.ends_with("data/execution/postbacks-2026-09-18.jsonl"));
}

#[test]
fn the_registered_path_and_limit_match_what_dhan_was_told() {
    assert_eq!(
        DEFAULT_POSTBACK_PATH, "/dhan/order-updates",
        "the fallback must match the URL registered with Dhan, since a wrong path \
         silently loses every order update"
    );
    assert_eq!(MAX_POSTBACK_BYTES, 64 * 1024);
}
