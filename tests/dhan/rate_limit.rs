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
