use super::*;

#[test]
fn a_day_is_revisited_until_both_its_cursors_reach_the_journal() {
    assert!(!stale(23, 23, 23, true));
    assert!(
        stale(23, 23, 0, true),
        "an outage left the projection behind"
    );
    assert!(stale(23, 10, 23, true), "a notice is still held for retry");
    assert!(
        !stale(23, 23, 0, false),
        "with no database, only the notifications can be behind"
    );
    assert!(
        stale(24, 23, 23, true),
        "the journal grew after both caught up"
    );
}
