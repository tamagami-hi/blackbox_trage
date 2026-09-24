use super::*;

use crate::market::calendar::Holidays;

const DAY: i64 = 86_400;
const OPEN: i64 = 9 * 3600 + 15 * 60;
const ENTRIES_CLOSE: i64 = 15 * 3600 + 20 * 60;
const CLOSE: i64 = 15 * 3600 + 30 * 60;

const WEDNESDAY: usize = 3;

fn wednesday() -> i64 {
    let day = clock::ist_day_number(clock::now_seconds());
    let mut candidate = day;
    while clock::weekday(candidate) != WEDNESDAY {
        candidate += 1;
    }
    candidate
}

fn at(day: i64, second_of_day: i64) -> i64 {
    day * DAY + second_of_day - clock::IST_OFFSET_SECONDS
}

#[test]
fn the_three_edges_follow_the_session_in_order() {
    let holidays = Holidays::default();
    let day = wednesday();

    assert_eq!(
        next_edge(at(day, OPEN - 1), &holidays),
        (Edge::Open, 1),
        "one second before the open, the open is what moves next"
    );
    assert_eq!(
        next_edge(at(day, OPEN), &holidays),
        (Edge::EntriesClose, ENTRIES_CLOSE - OPEN),
        "at the open, the next move is entries closing, not the stop"
    );
    assert_eq!(
        next_edge(at(day, ENTRIES_CLOSE - 1), &holidays),
        (Edge::EntriesClose, 1)
    );
    assert_eq!(
        next_edge(at(day, ENTRIES_CLOSE), &holidays),
        (Edge::Close, CLOSE - ENTRIES_CLOSE),
        "the ten minutes from 15:20 are the budget for getting flat"
    );
    assert_eq!(next_edge(at(day, CLOSE - 1), &holidays), (Edge::Close, 1));
    assert_eq!(
        next_edge(at(day, 11 * 3600), &holidays),
        (Edge::EntriesClose, ENTRIES_CLOSE - 11 * 3600),
        "a process started mid-session waits for the drain, not for a second open"
    );
}

#[test]
fn after_the_feed_closes_the_next_edge_is_the_next_trading_day_open() {
    let holidays = Holidays::default();
    let day = wednesday();

    let (edge, wait) = next_edge(at(day, 23 * 3600), &holidays);
    assert_eq!(edge, Edge::Open);
    assert!(wait > 0 && wait <= 3 * DAY, "{wait} is not a sane wait");
}

#[test]
fn a_closed_day_schedules_the_open_of_the_next_day_that_trades() {
    let holidays = Holidays::default();
    let day = wednesday();
    let (edge, wait) = next_edge(at(day, 4 * 3600), &holidays);
    assert_eq!(edge, Edge::Open);
    assert_eq!(wait, OPEN - 4 * 3600, "a trading day opens today");

    let saturday = {
        let mut candidate = day;
        while !clock::is_weekend(candidate) {
            candidate += 1;
        }
        candidate
    };
    let (edge, wait) = next_edge(at(saturday, 4 * 3600), &holidays);
    assert_eq!(edge, Edge::Open);
    assert!(
        wait > OPEN - 4 * 3600,
        "a weekend must not schedule an open for the same day"
    );
}

#[test]
fn the_feed_close_is_the_last_edge_of_a_trading_day() {
    let holidays = Holidays::default();
    let day = wednesday();
    const FEED_CLOSE: i64 = 15 * 3600 + 43 * 60;

    assert_eq!(
        next_edge(at(day, CLOSE), &holidays),
        (Edge::FeedClose, FEED_CLOSE - CLOSE),
        "the thirteen minutes after the close are the last chance to price an exit"
    );
    assert_eq!(
        next_edge(at(day, FEED_CLOSE - 1), &holidays),
        (Edge::FeedClose, 1)
    );

    let (edge, wait) = next_edge(at(day, FEED_CLOSE), &holidays);
    assert_eq!(edge, Edge::Open, "after the feed closes the day is over");
    assert_eq!(wait, DAY - FEED_CLOSE + OPEN);
}
