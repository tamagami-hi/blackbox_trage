use super::*;

use crate::market::calendar::Holidays;

const DAY: i64 = 86_400;
const OPEN: i64 = 9 * 3600 + 15 * 60;
const CLOSE: i64 = 15 * 3600 + 30 * 60;

fn wednesday() -> i64 {
    let day = clock::ist_day_number(clock::now_seconds());
    let mut candidate = day;
    while clock::is_weekend(candidate) {
        candidate += 1;
    }
    candidate
}

fn at(day: i64, second_of_day: i64) -> i64 {
    day * DAY + second_of_day - clock::IST_OFFSET_SECONDS
}

#[test]
fn the_open_is_next_before_it_and_the_close_is_next_after_it() {
    let holidays = Holidays::default();
    let day = wednesday();

    assert_eq!(
        next_edge(at(day, OPEN - 1), &holidays),
        (Edge::Open, 1),
        "one second before the open, the open is what moves next"
    );
    assert_eq!(
        next_edge(at(day, OPEN), &holidays),
        (Edge::Close, CLOSE - OPEN),
        "at the open, the next move is the close"
    );
    assert_eq!(next_edge(at(day, CLOSE - 1), &holidays), (Edge::Close, 1));
    assert_eq!(
        next_edge(at(day, 11 * 3600), &holidays),
        (Edge::Close, CLOSE - 11 * 3600),
        "a process started mid-session waits for the close, not for a second open"
    );
}

#[test]
fn after_the_close_the_next_edge_is_the_next_trading_day_open() {
    let holidays = Holidays::default();
    let day = wednesday();

    let (edge, wait) = next_edge(at(day, CLOSE), &holidays);
    assert_eq!(edge, Edge::Open);
    assert_eq!(
        wait,
        DAY - CLOSE + OPEN,
        "the close does not schedule a second close"
    );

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
