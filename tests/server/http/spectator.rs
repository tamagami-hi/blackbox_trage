use super::*;

#[test]
fn spectator_refuses_every_change_made_through_the_api() {
    for (method, path) in [
        (Method::POST, "/api/control/live_trading"),
        (Method::POST, "/api/profiles/day"),
        (Method::POST, "/api/profiles/day/apply"),
        (Method::POST, "/api/dhan/login"),
        (Method::POST, "/api/dhan/login/automated"),
        (Method::POST, "/api/execution/abc/unwind"),
        (Method::POST, "/api/telegram/enrol/reset"),
        (Method::PUT, "/api/control/kill_switch"),
        (Method::DELETE, "/api/profiles/day"),
    ] {
        assert!(refuses(&method, path, false), "{method} {path}");
        assert!(
            !refuses(&method, path, true),
            "master allows {method} {path}"
        );
    }
}

#[test]
fn spectator_still_shows_everything() {
    for path in [
        "/api/state",
        "/api/stream",
        "/api/profiles/day",
        "/api/trades",
        "/health",
    ] {
        assert!(!refuses(&Method::GET, path, false), "{path}");
    }
}

#[test]
fn dhans_own_calls_are_never_blocked_by_the_website_mode() {
    assert!(!refuses(&Method::GET, "/dhan/callback", false));
    assert!(!refuses(&Method::POST, "/dhan/order-updates", false));
}
