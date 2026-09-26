use super::*;

const STEP_START: u64 = 1_700_000_010 - (1_700_000_010 % STEP_SECONDS);

#[test]
fn no_failure_means_no_gap() {
    assert_eq!(gap_after(0), 0);
    assert_eq!(cooldown_left(0, STEP_START, STEP_START), 0);
}

#[test]
fn the_gap_doubles_after_each_failure_and_stops_at_the_ceiling() {
    assert_eq!(gap_after(1), FIRST_FAILURE_GAP_SECONDS);
    assert_eq!(gap_after(2), FIRST_FAILURE_GAP_SECONDS * 2);
    assert_eq!(gap_after(3), FIRST_FAILURE_GAP_SECONDS * 4);
    assert_eq!(gap_after(4), MAX_FAILURE_GAP_SECONDS);
    assert_eq!(
        gap_after(40),
        MAX_FAILURE_GAP_SECONDS,
        "a long losing streak must not overflow"
    );
}

#[test]
fn the_cooldown_counts_down_from_the_last_failure() {
    let failed_at = STEP_START;
    assert_eq!(
        cooldown_left(1, failed_at, failed_at),
        FIRST_FAILURE_GAP_SECONDS
    );
    assert_eq!(
        cooldown_left(1, failed_at, failed_at + 45),
        FIRST_FAILURE_GAP_SECONDS - 45
    );
    assert_eq!(
        cooldown_left(1, failed_at, failed_at + FIRST_FAILURE_GAP_SECONDS),
        0
    );
    assert_eq!(cooldown_left(2, failed_at, failed_at + 61), 59);
}

#[test]
fn a_code_with_enough_life_left_is_used_at_once() {
    assert_eq!(wait_for_fresh_code(None, STEP_START), 0);
    assert_eq!(wait_for_fresh_code(None, STEP_START + 4), 0);
}

#[test]
fn a_code_about_to_expire_waits_for_the_next_step() {
    let late = STEP_START + STEP_SECONDS - 10;
    assert_eq!(wait_for_fresh_code(None, late), 11);
}

#[test]
fn a_code_already_sent_is_never_sent_again_even_with_life_left() {
    let step = step_of(STEP_START);
    assert_eq!(
        wait_for_fresh_code(Some(step), STEP_START + 1),
        STEP_SECONDS,
        "Dhan refuses a code it has already seen, so the next attempt waits for a new one"
    );
    assert_eq!(wait_for_fresh_code(Some(step - 1), STEP_START + 1), 0);
}

#[test]
fn a_dhan_lockout_or_an_sms_otp_ends_the_day_and_an_ordinary_miss_does_not() {
    assert!(hopeless(
        "the browser login failed at totp-rejected: Dhan said: Too many attempts. Please try after some time"
    ));
    assert!(hopeless(
        "the browser login failed at otp: Dhan asked for an SMS OTP (\"Enter OTP sent to +91\")"
    ));
    assert!(!hopeless(
        "the browser login failed at totp-rejected: Dhan said: Invalid TOTP. 4 attempts left"
    ));
    assert!(!hopeless(
        "the browser login failed at unknown-field: an empty box asked for something unrecognised"
    ));
    assert!(
        !hopeless("the browser sidecar at http://login:8090/login did not answer"),
        "a sidecar that is down says nothing about Dhan"
    );
}
