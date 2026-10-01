use super::*;

fn ist(day: i64, second_of_day: i64) -> i64 {
    day * clock::SECONDS_PER_DAY + second_of_day - clock::IST_OFFSET_SECONDS
}

#[test]
fn a_second_counts_only_itself_and_a_day_counts_only_today() {
    let day = 20_720;
    let mut count = Count::default();
    let at = ist(day, 11 * 3600);

    count.note(at);
    count.note(at);
    count.note(at + 1);

    assert_eq!(
        count.this_second(at + 1),
        1,
        "the earlier second's calls are not this one's"
    );
    assert_eq!(
        count.this_second(at + 2),
        0,
        "a quiet second reads zero, not the last count"
    );
    assert_eq!(count.today(at + 2), 3);
    assert_eq!(
        count.today(ist(day + 1, 9 * 3600)),
        0,
        "yesterday's calls do not spend today's allowance"
    );

    count.note(ist(day + 1, 9 * 3600));
    assert_eq!(
        count.today(ist(day + 1, 9 * 3600)),
        1,
        "the day rolls at IST midnight"
    );
}

#[test]
fn the_busiest_second_is_the_most_in_any_one_second_today() {
    let day = 20_720;
    let mut count = Count::default();
    let at = ist(day, 11 * 3600);
    for _ in 0..16 {
        count.note(at);
    }
    for _ in 0..3 {
        count.note(at + 1);
    }

    assert_eq!(
        count.busiest_today(at + 1),
        16,
        "a burst of 16 stays the day's busiest"
    );
    assert_eq!(count.last_today(at + 1), Some(at + 1));
    assert_eq!(
        count.busiest_today(ist(day + 1, 9 * 3600)),
        0,
        "yesterday's burst does not stand for today"
    );
    assert_eq!(count.last_today(ist(day + 1, 9 * 3600)), None);
}
