use super::*;

#[test]
fn only_the_status_decides_a_throttle_never_the_words_dhan_chose() {
    let body = "{\"data\":{\"805\":\"Too many requests. Further requests may result in the user \
                being blocked.\"},\"status\":\"failed\"}";

    let throttled = Refusal::of_status(StatusCode::TOO_MANY_REQUESTS, body.to_owned());
    assert!(throttled.throttled());
    assert_eq!(throttled.detail(), body);

    assert!(
        !Refusal::of_status(StatusCode::INTERNAL_SERVER_ERROR, body.to_owned()).throttled(),
        "the same body under another status is a plain failure"
    );
    assert!(
        !Refusal::Failed("Too many requests".to_owned()).throttled(),
        "a failure that happens to mention too many requests is not a throttle"
    );
    assert!(
        !Refusal::of_status(StatusCode::BAD_REQUEST, "805".to_owned()).throttled(),
        "Dhan's 805 code under a 400 is not a rate limit"
    );
}

#[test]
fn only_a_session_or_subscription_dhan_will_not_serve_denies_the_account() {
    for status in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
        assert!(
            Refusal::of_status(status, "{}".to_owned()).denied(),
            "{status} refuses the account itself"
        );
    }
    for code in ["DH-901", "DH-902", "DH-903"] {
        assert!(
            Refusal::of_status(
                StatusCode::BAD_REQUEST,
                format!("{{\"errorCode\":\"{code}\"}}")
            )
            .denied(),
            "{code} names the account's session, Data API access or standing"
        );
    }
    for (status, body) in [
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "{\"errorCode\":\"DH-908\"}",
        ),
        (StatusCode::BAD_GATEWAY, ""),
        (StatusCode::BAD_REQUEST, "{\"errorCode\":\"DH-905\"}"),
    ] {
        assert!(
            !Refusal::of_status(status, body.to_owned()).denied(),
            "{status} {body} is a failed call, not a refused account"
        );
    }
    let throttled = Refusal::of_status(StatusCode::TOO_MANY_REQUESTS, "DH-904".to_owned());
    assert!(throttled.throttled() && !throttled.denied());
}
