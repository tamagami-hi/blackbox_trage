use super::*;

const RFC_SECRET: &[u8] = b"12345678901234567890";

#[test]
fn matches_the_rfc_6238_sha1_test_vectors() {
    let cases = [
        (59u64, "287082"),
        (1_111_111_109, "081804"),
        (1_111_111_111, "050471"),
        (1_234_567_890, "005924"),
        (2_000_000_000, "279037"),
        (20_000_000_000, "353130"),
    ];

    for (at, expected) in cases {
        assert_eq!(
            code_at(RFC_SECRET, at),
            expected,
            "RFC 6238 vector for t={at} must match; a wrong code fails 2FA silently"
        );
    }
}

#[test]
fn a_code_is_always_six_digits_including_leading_zeros() {
    let code = code_at(RFC_SECRET, 1_234_567_890);
    assert_eq!(code, "005924");
    assert_eq!(code.len(), 6);
    assert!(code.chars().all(|c| c.is_ascii_digit()));
}

#[test]
fn the_code_is_stable_inside_a_step_and_changes_across_one() {
    let base = 1_111_111_110;
    let step_start = base - (base % 30);

    let first = code_at(RFC_SECRET, step_start);
    assert_eq!(
        code_at(RFC_SECRET, step_start + 29),
        first,
        "the whole 30 second window must yield one code"
    );
    assert_ne!(
        code_at(RFC_SECRET, step_start + 30),
        first,
        "crossing the window must yield a new code"
    );
}

#[test]
fn seconds_remaining_counts_down_to_the_window_edge() {
    let step_start = 1_700_000_000 - (1_700_000_000 % 30);
    assert_eq!(seconds_remaining(step_start), 30);
    assert_eq!(seconds_remaining(step_start + 1), 29);
    assert_eq!(seconds_remaining(step_start + 29), 1);
    assert_eq!(seconds_remaining(step_start + 30), 30);
}

#[test]
fn base32_decodes_the_rfc_4648_alphabet_and_ignores_padding_and_spaces() {
    assert_eq!(
        decode_base32("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
        RFC_SECRET
    );
    assert_eq!(
        decode_base32("gezd gnbv gy3t qojq gezd gnbv gy3t qojq").unwrap(),
        RFC_SECRET,
        "an authenticator shows the seed in spaced lowercase groups"
    );
    assert_eq!(decode_base32("MFRGG===").unwrap(), b"abc");
}

#[test]
fn base32_refuses_input_that_is_not_base32() {
    assert!(decode_base32("MFRGG1").is_err(), "1 is not in the alphabet");
    assert!(decode_base32("MFRGG!").is_err());
    assert!(
        decode_base32("").is_err(),
        "an empty secret must not silently work"
    );
    assert!(decode_base32("====").is_err());
}

#[test]
fn base32_encoding_round_trips_and_matches_the_rfc_4648_vectors() {
    assert_eq!(
        encode_base32(RFC_SECRET),
        "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
    );
    assert_eq!(encode_base32(b"abc"), "MFRGG");
    assert_eq!(encode_base32(b"f"), "MY");
    assert_eq!(encode_base32(b"fooba"), "MZXW6YTB");
    let seed: Vec<u8> = (0u8..20)
        .map(|at| at.wrapping_mul(37).wrapping_add(11))
        .collect();
    assert_eq!(
        decode_base32(&encode_base32(&seed)).unwrap(),
        seed,
        "a seed shown to an authenticator must decode back to the bytes the engine verifies with"
    );
}

#[test]
fn a_step_code_equals_the_code_at_any_second_inside_that_step() {
    let at = 1_111_111_109;
    assert_eq!(
        code_for_step(RFC_SECRET, step_of(at)),
        code_at(RFC_SECRET, at)
    );
    assert_eq!(code_for_step(RFC_SECRET, step_of(at)), "081804");
}
