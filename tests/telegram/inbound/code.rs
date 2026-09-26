use super::*;
use crate::otp::code_at;

const SECRET: &[u8] = b"12345678901234567890";
const NOW: u64 = 1_700_000_010;

fn wrong(now: u64) -> String {
    let right = code_at(SECRET, now);
    let flipped = (right.parse::<u32>().unwrap() + 1) % 1_000_000;
    format!("{flipped:06}")
}

#[test]
fn the_current_code_is_accepted_and_names_its_step() {
    let mut guard = CodeGuard::default();
    let code = code_at(SECRET, NOW);
    assert_eq!(
        guard.check(SECRET, Some(&code), None, NOW),
        Ok(step_of(NOW))
    );
}

#[test]
fn one_step_of_clock_drift_either_way_is_tolerated_and_two_is_not() {
    let mut guard = CodeGuard::default();
    let previous = code_at(SECRET, NOW - 30);
    let next = code_at(SECRET, NOW + 30);
    let expired = code_at(SECRET, NOW - 60);
    assert_eq!(
        guard.check(SECRET, Some(&previous), None, NOW),
        Ok(step_of(NOW) - 1)
    );
    assert_eq!(
        guard.check(SECRET, Some(&next), None, NOW),
        Ok(step_of(NOW) + 1)
    );
    assert_eq!(
        guard.check(SECRET, Some(&expired), None, NOW),
        Err(Refusal::Wrong { locked_until: None }),
        "a code two steps old is expired"
    );
}

#[test]
fn a_missing_code_is_refused_without_counting_as_a_guess() {
    let mut guard = CodeGuard::default();
    for _ in 0..FAILURE_LIMIT * 2 {
        assert_eq!(guard.check(SECRET, None, None, NOW), Err(Refusal::Missing));
    }
    let code = code_at(SECRET, NOW);
    assert!(guard.check(SECRET, Some(&code), None, NOW).is_ok());
}

#[test]
fn a_code_accepted_once_is_refused_the_second_time() {
    let mut guard = CodeGuard::default();
    let code = code_at(SECRET, NOW);
    let step = guard.check(SECRET, Some(&code), None, NOW).unwrap();
    assert_eq!(
        guard.check(SECRET, Some(&code), Some(step), NOW + 5),
        Err(Refusal::Reused)
    );
    let previous = code_at(SECRET, NOW - 30);
    assert_eq!(
        guard.check(SECRET, Some(&previous), Some(step), NOW),
        Err(Refusal::Reused),
        "an older code inside the drift window must not arm again either"
    );
}

#[test]
fn the_fifth_wrong_code_locks_and_the_sixth_attempt_is_refused_even_when_right() {
    let mut guard = CodeGuard::default();
    for attempt in 1..FAILURE_LIMIT {
        assert_eq!(
            guard.check(SECRET, Some(&wrong(NOW)), None, NOW + attempt as u64),
            Err(Refusal::Wrong { locked_until: None }),
            "attempt {attempt}"
        );
    }
    let at = NOW + FAILURE_LIMIT as u64;
    assert_eq!(
        guard.check(SECRET, Some(&wrong(at)), None, at),
        Err(Refusal::Wrong {
            locked_until: Some(at + LOCKOUT_SECONDS)
        })
    );
    let right = code_at(SECRET, at + 1);
    assert_eq!(
        guard.check(SECRET, Some(&right), None, at + 1),
        Err(Refusal::Locked {
            until: at + LOCKOUT_SECONDS
        })
    );
    let after = at + LOCKOUT_SECONDS;
    let right = code_at(SECRET, after);
    assert_eq!(
        guard.check(SECRET, Some(&right), None, after),
        Ok(step_of(after))
    );
}

#[test]
fn wrong_codes_spread_wider_than_the_window_never_lock() {
    let mut guard = CodeGuard::default();
    for attempt in 0..FAILURE_LIMIT as u64 * 3 {
        let at = NOW + attempt * (FAILURE_WINDOW_SECONDS / 4);
        assert_eq!(
            guard.check(SECRET, Some(&wrong(at)), None, at),
            Err(Refusal::Wrong { locked_until: None }),
            "attempt {attempt}"
        );
    }
}
