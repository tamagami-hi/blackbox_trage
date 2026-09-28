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
        (Method::POST, "/api/execution/abc/exit"),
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

#[test]
fn every_api_route_is_registered_before_the_guard_that_locks_it() {
    let source = include_str!("../../../src/server/http/mod.rs");
    let layer = source
        .find("route_layer")
        .expect("the spectator guard is applied as a route layer");

    let mut checked = 0;
    for (at, _) in source.match_indices(".route(\"/api/") {
        assert!(
            at < layer,
            "an /api/ route registered after the route_layer escapes the spectator lock: {}",
            source[at..].lines().next().unwrap_or_default()
        );
        checked += 1;
    }
    assert!(
        checked >= 9,
        "the sweep found only {checked} /api/ routes; a guard that matches nothing passes \
         vacuously"
    );
    assert!(
        source.contains(".route(\"/api/execution/{intent}/exit\""),
        "the manual exit route is served"
    );
}
