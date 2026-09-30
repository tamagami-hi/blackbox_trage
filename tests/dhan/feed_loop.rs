use super::*;

#[test]
fn the_first_frame_has_no_gap_and_the_next_one_is_measured_in_microseconds() {
    assert_eq!(
        frame_gap(None, 4_000),
        None,
        "the first frame of a connection has nothing to measure against"
    );
    assert_eq!(
        frame_gap(Some(4_000), 4_420),
        Some(420),
        "frames arrive a few hundred microseconds apart, which a millisecond clock floors to zero"
    );
    assert_eq!(frame_gap(Some(4_000), 1_004_000), Some(1_000_000));
}

#[test]
fn a_clock_that_appears_to_run_backwards_yields_no_negative_gap() {
    assert_eq!(
        frame_gap(Some(9_000), 8_000),
        Some(0),
        "a gap must never wrap; zero is the honest answer"
    );
}
