use super::*;

const TEN_AM: i64 = 10 * 3600;
const AFTER_STOP: i64 = 15 * 3600 + 31 * 60;

#[test]
fn a_box_closing_or_the_first_look_after_the_stop_starts_a_check() {
    assert!(!due(TEN_AM, false, Some(3), Some(3)), "nothing changed");
    assert!(due(TEN_AM, false, Some(4), Some(3)), "a box resolved");
    assert!(
        !due(TEN_AM, false, Some(4), None),
        "the first look only learns the count"
    );
    assert!(
        due(AFTER_STOP, false, Some(3), Some(3)),
        "once after the 15:30 stop"
    );
    assert!(
        !due(AFTER_STOP, true, Some(3), Some(3)),
        "and only once that day"
    );
}
