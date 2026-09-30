use super::*;

#[test]
fn the_last_second_is_the_one_that_finished_not_the_one_still_counting() {
    let rate = SecondCount::default();
    rate.add(3, 100);
    rate.add(2, 100);
    assert_eq!(
        rate.last_second(100),
        0,
        "nothing finished before second 100 was counted"
    );
    assert_eq!(
        rate.last_second(101),
        5,
        "second 100 is finished once 101 begins, even before anything arrives in 101"
    );

    rate.add(7, 101);
    assert_eq!(rate.last_second(101), 5);
    assert_eq!(rate.last_second(102), 7);
}

#[test]
fn a_quiet_stretch_reads_as_nothing_rather_than_the_last_busy_second() {
    let rate = SecondCount::default();
    rate.add(9, 200);
    assert_eq!(
        rate.last_second(203),
        0,
        "a feed silent for seconds moved nothing"
    );
    rate.add(1, 205);
    assert_eq!(
        rate.last_second(205),
        0,
        "the second before 205 was silent, so 200's count must not carry into it"
    );
}
