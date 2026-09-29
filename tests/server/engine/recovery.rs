use super::*;

fn open_market(failed_attempts: u32) -> Standing {
    Standing {
        failed_attempts,
        market_open: true,
        forced_login_ms_ago: None,
    }
}

fn lost(settled: bool) -> Cycled {
    Cycled::Feed(Ended::lost("the Dhan feed socket ended", settled))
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
fn a_lost_feed_that_had_settled_reconnects_with_no_wait() {
    assert_eq!(
        recovery_of(&lost(true), &open_market(0)),
        Recovery::AtOnce,
        "an open box cannot be priced for an exit while the feed is down, so nothing is gained by \
         waiting 5 s first"
    );
    assert_eq!(
        recovery_of(
            &Cycled::Feed(Ended::Closed {
                detail: "Dhan closed the feed socket".to_owned(),
                settled: true,
            }),
            &open_market(3)
        ),
        Recovery::AtOnce,
        "a close frame is still a loss of the feed, and its slot is free at once"
    );
    assert!(
        Ended::lost("gone", true).opened_the_socket(),
        "a loss follows an open socket, so its slot is held for the 40 s window"
    );
}

#[test]
fn a_connection_that_dropped_before_it_settled_is_flapping_and_waits() {
    assert_eq!(
        recovery_of(&lost(false), &open_market(0)),
        Recovery::After(FIRST_ATTEMPT_WAIT),
        "Dhan accepted the socket and dropped it at once; reconnecting in a loop is the repeated \
         request its 805 warns about"
    );
    assert_eq!(
        recovery_of(&lost(false), &open_market(1)),
        Recovery::After(SECOND_ATTEMPT_WAIT)
    );
    assert_eq!(
        recovery_of(&lost(false), &open_market(9)),
        Recovery::After(MARKET_HOURS_WAIT)
    );
    assert!(
        !Ended::lost("gone", false).settled(),
        "a flap must not reset the steps, or they would never climb"
    );
    assert!(Ended::lost("gone", true).settled());
}

#[test]
fn only_an_attempt_that_failed_to_open_or_a_flap_waits_one_then_two_then_five_seconds() {
    assert_eq!(
        recovery_of(&never_opened(), &open_market(0)),
        Recovery::After(FIRST_ATTEMPT_WAIT)
    );
    assert_eq!(
        recovery_of(&never_opened(), &open_market(1)),
        Recovery::After(SECOND_ATTEMPT_WAIT)
    );
    assert_eq!(
        recovery_of(&never_opened(), &open_market(2)),
        Recovery::After(MARKET_HOURS_WAIT)
    );
    assert_eq!(
        recovery_of(&never_opened(), &open_market(40)),
        Recovery::After(MARKET_HOURS_WAIT),
        "the steps stop at 5 s while the market is open rather than doubling to 300 s"
    );
    assert_eq!(
        recovery_of(
            &never_opened(),
            &Standing {
                market_open: false,
                ..open_market(0)
            }
        ),
        Recovery::Backoff,
        "outside market hours the old 5 s to 300 s backoff stands, since nothing is missed"
    );
    assert!(
        !Ended::NeverOpened("gone".to_owned()).settled(),
        "a connect that never opened holds no slot and settles nothing"
    );
}

#[test]
fn an_expired_or_invalid_token_goes_through_a_fresh_login_once() {
    assert_eq!(
        recovery_of(&disconnected(ACCESS_TOKEN_EXPIRED), &open_market(0)),
        Recovery::FreshLogin
    );
    assert_eq!(
        recovery_of(&disconnected(ACCESS_TOKEN_INVALID), &open_market(5)),
        Recovery::FreshLogin
    );
    assert_eq!(
        recovery_of(
            &disconnected(ACCESS_TOKEN_EXPIRED),
            &Standing {
                forced_login_ms_ago: Some(LOGIN_LOOP_MILLIS + 1),
                ..open_market(0)
            }
        ),
        Recovery::FreshLogin,
        "a refusal long after the last login is worth one more login"
    );
}

#[test]
fn a_second_token_refusal_after_a_fresh_login_stops_rather_than_logging_in_again() {
    for code in [ACCESS_TOKEN_EXPIRED, ACCESS_TOKEN_INVALID] {
        let recovery = recovery_of(
            &disconnected(code),
            &Standing {
                forced_login_ms_ago: Some(30_000),
                ..open_market(0)
            },
        );
        let Recovery::StopAndAlert(detail) = recovery else {
            panic!("code {code} must not log in again in a loop: {recovery:?}");
        };
        assert!(
            detail.contains("locked this account out before"),
            "the operator is told why it stopped, since repeated TOTP logins have locked the \
             account: {detail}"
        );
    }
}

#[test]
fn a_refusal_that_reconnecting_cannot_fix_stops_and_alerts() {
    for code in [
        DATA_APIS_NOT_SUBSCRIBED,
        AUTHENTICATION_FAILED,
        CLIENT_ID_INVALID,
    ] {
        let recovery = recovery_of(&disconnected(code), &open_market(0));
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
        recovery_of(&disconnected(TOO_MANY_CONNECTIONS), &open_market(0)),
        Recovery::AtOnce,
        "805 has already given up a depth socket, so the feed itself comes straight back"
    );
    assert_eq!(
        recovery_of(&disconnected(INTERNAL_SERVER_ERROR), &open_market(0)),
        Recovery::AtOnce
    );
    assert_eq!(
        recovery_of(&disconnected(899), &open_market(0)),
        Recovery::AtOnce
    );
}

#[test]
fn a_login_or_universe_failure_and_the_days_end_keep_the_old_backoff() {
    assert_eq!(
        recovery_of(
            &Cycled::LoginFailed("no session".to_owned()),
            &open_market(0)
        ),
        Recovery::Backoff
    );
    assert_eq!(
        recovery_of(
            &Cycled::UniverseFailed("no master".to_owned()),
            &open_market(0)
        ),
        Recovery::Backoff
    );
    assert_eq!(
        recovery_of(&Cycled::Feed(Ended::WindowClosed), &open_market(0)),
        Recovery::Backoff,
        "the feed window ending is not a loss to recover from"
    );
    assert_eq!(
        recovery_of(&Cycled::Parked, &Standing::default()),
        Recovery::Backoff
    );
}
