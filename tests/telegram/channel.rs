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
