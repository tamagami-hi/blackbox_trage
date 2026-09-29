use super::*;

fn lost() -> Cycled {
    Cycled::Feed(Ended::Lost("the Dhan feed socket ended".to_owned()))
}

fn never_opened() -> Cycled {
    Cycled::Feed(Ended::NeverOpened(
        "the Dhan feed socket would not open".to_owned(),
    ))
}

fn disconnected(code: i16) -> Cycled {
    Cycled::Feed(Ended::Disconnected {
        code,
        detail: "the main feed's own frame carried the code".to_owned(),
    })
}

#[test]
fn a_lost_feed_reconnects_with_no_wait() {
    assert_eq!(
        recovery_of(&lost(), 0, true),
        Recovery::AtOnce,
        "an open box cannot be priced for an exit while the feed is down, so nothing is gained by \
         waiting 5 s first"
    );
    assert_eq!(
        recovery_of(
            &Cycled::Feed(Ended::Closed("Dhan closed the feed socket".to_owned())),
            3,
            true
        ),
        Recovery::AtOnce,
        "a close frame is still a loss of the feed, and its slot is free at once"
    );
    assert!(
        Ended::Lost("gone".to_owned()).opened_the_socket(),
        "a loss follows an open socket, so its slot is held for the 40 s window"
    );
}

#[test]
fn only_an_attempt_that_failed_to_open_waits_and_it_waits_one_then_two_then_five_seconds() {
    assert_eq!(
        recovery_of(&never_opened(), 0, true),
        Recovery::After(FIRST_ATTEMPT_WAIT)
    );
    assert_eq!(
        recovery_of(&never_opened(), 1, true),
        Recovery::After(SECOND_ATTEMPT_WAIT)
    );
    assert_eq!(
        recovery_of(&never_opened(), 2, true),
        Recovery::After(MARKET_HOURS_WAIT)
    );
    assert_eq!(
        recovery_of(&never_opened(), 40, true),
        Recovery::After(MARKET_HOURS_WAIT),
        "the steps stop at 5 s while the market is open rather than doubling to 300 s"
    );
    assert_eq!(
        recovery_of(&never_opened(), 0, false),
        Recovery::Backoff,
        "outside market hours the old 5 s to 300 s backoff stands, since nothing is missed"
    );
    assert!(
        !Ended::NeverOpened("gone".to_owned()).opened_the_socket(),
        "a connect that never opened holds no slot"
    );
}

#[test]
fn an_expired_or_invalid_token_goes_through_a_fresh_login() {
    assert_eq!(
        recovery_of(&disconnected(807), 0, true),
        Recovery::FreshLogin
    );
    assert_eq!(
        recovery_of(&disconnected(809), 5, true),
        Recovery::FreshLogin
    );
}

#[test]
fn a_refusal_that_reconnecting_cannot_fix_stops_and_alerts() {
    for code in [
        DATA_APIS_NOT_SUBSCRIBED,
        AUTHENTICATION_FAILED,
        CLIENT_ID_INVALID,
    ] {
        let recovery = recovery_of(&disconnected(code), 0, true);
        let Recovery::StopAndAlert(detail) = recovery else {
            panic!("code {code} must stop rather than hammer Dhan: {recovery:?}");
        };
        assert!(
            detail.contains("may result in the user being blocked"),
            "the operator is told why the engine stopped: {detail}"
        );
    }
}

#[test]
fn a_shed_or_an_internal_error_reconnects_at_once() {
    assert_eq!(
        recovery_of(&disconnected(TOO_MANY_CONNECTIONS), 0, true),
        Recovery::AtOnce,
        "805 has already given up a depth socket, so the feed itself comes straight back"
    );
    assert_eq!(
        recovery_of(&disconnected(INTERNAL_SERVER_ERROR), 0, true),
        Recovery::AtOnce
    );
    assert_eq!(recovery_of(&disconnected(899), 0, true), Recovery::AtOnce);
}

#[test]
fn a_login_or_universe_failure_and_the_days_end_keep_the_old_backoff() {
    assert_eq!(
        recovery_of(&Cycled::LoginFailed("no session".to_owned()), 0, true),
        Recovery::Backoff
    );
    assert_eq!(
        recovery_of(&Cycled::UniverseFailed("no master".to_owned()), 0, true),
        Recovery::Backoff
    );
    assert_eq!(
        recovery_of(&Cycled::Feed(Ended::WindowClosed), 0, true),
        Recovery::Backoff,
        "the feed window ending is not a loss to recover from"
    );
    assert_eq!(recovery_of(&Cycled::Parked, 0, false), Recovery::Backoff);
}
