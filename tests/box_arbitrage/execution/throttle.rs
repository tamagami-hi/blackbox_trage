use super::*;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{INTENT, dispatched, entry, record};

fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

#[test]
fn ten_legs_go_in_a_second_and_the_eleventh_waits_for_the_first_to_age_out() {
    let start = Instant::now();
    let mut meter = OrderMeter::default();
    for leg in 0..10 {
        meter.take(at(start, leg * 50)).expect("inside the ceiling");
    }
    assert_eq!(meter.wait(at(start, 450)), Duration::from_millis(550));
    assert!(
        meter.take(at(start, 450)).is_err(),
        "a leg early is refused, never sent"
    );
    meter
        .take(at(start, 1_000))
        .expect("the first has aged out");
    assert_eq!(meter.busiest_second(), 10);
    assert_eq!(meter.today(), 11);
}

#[test]
fn the_minute_and_the_hour_bind_after_the_second_does_not() {
    let start = Instant::now();
    let mut meter = OrderMeter::default();
    for leg in 0..250 {
        meter
            .take(at(start, leg * 100))
            .expect("ten a second for 25 seconds");
    }
    assert_eq!(
        meter.wait(at(start, 25_000)),
        Duration::from_secs(35),
        "250 a minute: the next waits for the first to leave the minute"
    );

    let mut meter = OrderMeter::default();
    for leg in 0..1_000 {
        let minute = leg / 250;
        let within = leg % 250;
        meter
            .take(at(start, minute * 60_000 + within * 100))
            .expect("250 a minute for four minutes");
    }
    assert_eq!(
        meter.wait(at(start, 240_000)),
        Duration::from_secs(3_360),
        "1,000 an hour: the next waits for the first to leave the hour"
    );
}

#[test]
fn the_day_cap_refuses_rather_than_waits() {
    let mut meter = OrderMeter::with_room(1);
    let now = Instant::now();
    meter.take(now).expect("one left");
    assert_eq!(meter.room_today(), 0);
    assert!(meter.take(now + Duration::from_secs(10)).is_err());
}

#[test]
fn a_restart_resumes_todays_live_count_and_ignores_carried_and_paper_records() {
    let mut live = entry(45_000);
    live.mode = Mode::Live;
    let records = vec![
        record(
            1,
            crate::box_arbitrage::execution::records::Event::EntryIntent(Box::new(live)),
        ),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(3, dispatched(1, BoxPhase::Entry)),
        record(4, dispatched(2, BoxPhase::Entry)),
    ];
    let day_began_ms = records[2].at_ms;
    assert_eq!(
        OrderMeter::resumed(&records, day_began_ms).today(),
        2,
        "a leg dispatched before today's open was yesterday's order"
    );

    let mut paper = records;
    if let crate::box_arbitrage::execution::records::Event::EntryIntent(intent) =
        &mut paper[0].event
    {
        intent.mode = Mode::Paper;
        assert_eq!(intent.intent, INTENT);
    }
    assert_eq!(
        OrderMeter::resumed(&paper, day_began_ms).today(),
        0,
        "a paper leg never reached Dhan, so it spends none of the day's orders"
    );
}

#[test]
fn after_dhan_refuses_an_order_for_its_rate_the_next_waits_out_the_second() {
    let start = Instant::now();
    let mut meter = OrderMeter::default();
    meter.take(start).expect("inside the ceiling");

    meter.throttled(at(start, 100));

    assert_eq!(
        meter.wait(at(start, 100)),
        Duration::from_secs(1),
        "Dhan counted more than this meter did, so the next order waits a whole window"
    );
    assert!(
        meter.take(at(start, 600)).is_err(),
        "an order inside the window is refused, never sent"
    );
    meter
        .take(at(start, 1_100))
        .expect("the window Dhan refused in has passed");
    assert_eq!(
        meter.today(),
        2,
        "the refused placement was never sent, so it is not counted"
    );
}
