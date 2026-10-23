use super::*;

const NOW: i64 = 1_792_000_000;
const ASKED: &str = "1100000001";

fn answer<'held>(status: u16, body: &'held str) -> Answer<'held> {
    Answer {
        status,
        server: None,
        location: None,
        retry_after: None,
        body: body.as_bytes(),
    }
}

fn token_body(client: &str, expires_in: i64) -> String {
    format!(
        r#"{{"client_id":"{client}","access_token":"eyJ.a.b","obtained_at":"2026-10-23T08:31:00+05:30","expires_at":"2026-10-24T08:31:00+05:30","expires_in":{expires_in}}}"#
    )
}

fn stops(reply: Reply) -> String {
    match reply {
        Reply::Stop(detail) => detail,
        _ => panic!("expected the fetch to stop"),
    }
}

#[test]
fn a_token_is_taken_with_its_expiry_from_expires_in_and_its_day_from_obtained_at() {
    let body = token_body(ASKED, 86_342);
    let Reply::Token(fetched) = classify(&answer(200, &body), ASKED, NOW) else {
        panic!("expected a token");
    };
    assert_eq!(fetched.client_id, ASKED);
    assert_eq!(fetched.access_token, "eyJ.a.b");
    assert_eq!(fetched.expires_at, NOW + 86_342);
    assert_eq!(
        fetched.obtained_at,
        time::macros::datetime!(2026-10-23 08:31:00 +05:30).unix_timestamp(),
        "the +05:30 offset is read, not dropped"
    );
}

#[test]
fn a_token_for_another_client_or_an_unusable_one_stops() {
    assert!(
        stops(classify(
            &answer(200, &token_body("2200000002", 600)),
            ASKED,
            NOW
        ))
        .contains("2200000002")
    );
    stops(classify(&answer(200, &token_body(ASKED, 0)), ASKED, NOW));
    stops(classify(
        &answer(200, r#"{"client_id":"1100000001"}"#),
        ASKED,
        NOW,
    ));
}

#[test]
fn a_used_code_and_no_token_yet_wait_as_retry_after_says_within_bounds() {
    let mut used = answer(409, r#"{"error":"code_already_used"}"#);
    used.retry_after = Some("12");
    assert!(matches!(classify(&used, ASKED, NOW), Reply::CodeUsed(wait) if wait.as_secs() == 12));

    let mut early = answer(503, r#"{"error":"no_token_yet"}"#);
    early.retry_after = Some("120");
    assert!(
        matches!(classify(&early, ASKED, NOW), Reply::NoTokenYet(wait) if wait.as_secs() == 120)
    );
    early.retry_after = Some("5");
    assert!(
        matches!(classify(&early, ASKED, NOW), Reply::NoTokenYet(wait) if wait.as_secs() == 30)
    );
    early.retry_after = Some("9000");
    assert!(
        matches!(classify(&early, ASKED, NOW), Reply::NoTokenYet(wait) if wait.as_secs() == 300)
    );
    early.retry_after = None;
    assert!(
        matches!(classify(&early, ASKED, NOW), Reply::NoTokenYet(wait) if wait.as_secs() == 60)
    );
}

#[test]
fn locked_and_rate_limited_wait_and_never_stop() {
    let mut locked = answer(429, r#"{"error":"locked"}"#);
    locked.retry_after = Some("540");
    assert!(
        matches!(classify(&locked, ASKED, NOW), Reply::Throttled(wait, _) if wait.as_secs() == 540)
    );
    let limited = answer(429, r#"{"error":"rate_limited"}"#);
    assert!(
        matches!(classify(&limited, ASKED, NOW), Reply::Throttled(wait, _) if wait.as_secs() == 60)
    );
}

#[test]
fn unauthorized_not_configured_and_bad_request_stop_rather_than_loop() {
    assert!(
        stops(classify(
            &answer(401, r#"{"error":"unauthorized"}"#),
            ASKED,
            NOW
        ))
        .contains("seed")
    );
    stops(classify(
        &answer(503, r#"{"error":"not_configured"}"#),
        ASKED,
        NOW,
    ));
    stops(classify(
        &answer(400, r#"{"error":"bad_request"}"#),
        ASKED,
        NOW,
    ));
}

#[test]
fn cloudflare_refusals_and_redirects_stop_and_name_no_query() {
    let mut blocked = answer(403, "<html><title>Forbidden</title></html>");
    blocked.server = Some("cloudflare");
    assert!(stops(classify(&blocked, ASKED, NOW)).contains("service token"));

    let mut banned = answer(403, "error code: 1010");
    banned.server = Some("cloudflare");
    assert!(stops(classify(&banned, ASKED, NOW)).contains("1010"));

    let mut redirected = answer(302, "");
    redirected.location =
        Some("https://team.cloudflareaccess.com/cdn-cgi/access/login?redirect=QUERYVALUE");
    let detail = stops(classify(&redirected, ASKED, NOW));
    assert!(detail.contains("team.cloudflareaccess.com"), "{detail}");
    assert!(!detail.contains("QUERYVALUE"), "{detail}");
}

#[test]
fn anything_else_is_a_passing_outage_left_to_the_engines_backoff() {
    assert!(matches!(
        classify(&answer(502, "bad gateway"), ASKED, NOW),
        Reply::Unavailable(_)
    ));
    assert!(matches!(
        classify(&answer(503, ""), ASKED, NOW),
        Reply::Unavailable(_)
    ));
}
