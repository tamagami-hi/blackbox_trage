use std::os::unix::fs::PermissionsExt;

use super::*;

fn temporary() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("secrets").join("telegram-totp.json");
    (directory, path)
}

#[test]
fn enrolment_shows_the_seed_once_and_refuses_the_second_call() {
    let (_directory, path) = temporary();
    let enrolment = enrol(&path, "algogon.xyz").unwrap();
    assert!(
        enrolment.svg.contains("<svg"),
        "the QR is an SVG the console can show"
    );
    assert_eq!(
        load(&path).unwrap().secret,
        decode_base32(&enrolment.secret).unwrap(),
        "the key shown is the key the engine verifies with"
    );
    let again = enrol(&path, "algogon.xyz");
    assert!(again.is_err(), "the seed must never be shown twice");
    assert_eq!(
        load(&path).unwrap().secret,
        decode_base32(&enrolment.secret).unwrap(),
        "a refused enrolment must not replace the seed"
    );
}

#[test]
fn the_seed_file_is_readable_by_its_owner_only() {
    let (_directory, path) = temporary();
    enrol(&path, "engine").unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_reset_rotates_the_seed_and_forgets_the_last_step() {
    let (_directory, path) = temporary();
    let first = enrol(&path, "engine").unwrap();
    let secret = decode_base32(&first.secret).unwrap();
    record_step(&path, &secret, 7).unwrap();
    let second = reset(&path, "engine").unwrap();
    assert_ne!(first.secret, second.secret);
    let loaded = load(&path).unwrap();
    assert_eq!(loaded.secret, decode_base32(&second.secret).unwrap());
    assert_eq!(loaded.last_step, None);
}

#[test]
fn a_step_is_recorded_only_against_the_seed_that_verified_it() {
    let (_directory, path) = temporary();
    let enrolment = enrol(&path, "engine").unwrap();
    let secret = decode_base32(&enrolment.secret).unwrap();
    assert!(
        record_step(&path, b"not the enrolled seed", 9).is_err(),
        "a code checked against a seed that was reset meanwhile must not restore that seed"
    );
    assert_eq!(load(&path).unwrap().last_step, None);
    record_step(&path, &secret, 9).unwrap();
    assert_eq!(load(&path).unwrap().last_step, Some(9));
}

#[test]
fn the_uri_is_the_default_every_authenticator_understands() {
    assert_eq!(
        uri("GEZDGNBV", "algogon.xyz"),
        "otpauth://totp/blackbox_trage:algogon.xyz?secret=GEZDGNBV&issuer=blackbox_trage&algorithm=SHA1&digits=6&period=30"
    );
}

#[test]
fn a_first_enrolment_racing_another_cannot_overwrite_the_seed_it_lost_to() {
    let (_directory, path) = temporary();
    let winner = enrol(&path, "engine").unwrap();
    let loser = create(&path, "engine", Replace::Never);
    assert!(
        loser.is_err(),
        "a second enrolment that passed the existence check before the first wrote must still fail"
    );
    assert_eq!(
        load(&path).unwrap().secret,
        decode_base32(&winner.secret).unwrap()
    );
}
