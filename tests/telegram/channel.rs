use super::*;

#[test]
fn a_refusal_carries_telegrams_own_reason() {
    assert_eq!(
        refusal(400, Some("Bad Request: message is too long")),
        "Telegram returned HTTP 400: Bad Request: message is too long"
    );
    assert_eq!(
        refusal(502, None),
        "Telegram returned HTTP 502 with no description"
    );
}

#[test]
fn a_message_goes_as_html_and_its_plain_fallback_carries_no_parse_mode() {
    let marked = body("-100", "<b>x</b>", true);
    assert_eq!(marked["parse_mode"], "HTML");
    assert_eq!(marked["link_preview_options"]["is_disabled"], true);
    let plain = body("-100", "x", false);
    assert!(plain.get("parse_mode").is_none());
}

#[test]
fn only_a_markup_refusal_sends_the_message_again_as_plain_text() {
    assert!(unparsable(&refusal(
        400,
        Some("Bad Request: can't parse entities: Unsupported start tag \"x\" at byte offset 3")
    )));
    assert!(!unparsable(&refusal(
        400,
        Some("Bad Request: chat not found")
    )));
}
