use std::time::Duration;

use super::*;
use crate::market::clock::day_number_of;

fn at(date: &str, hour: i64, minute: i64) -> i64 {
    day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS
        + hour * 3600
        + minute * 60
}

#[test]
fn a_weekend_is_parked_as_a_day_nothing_runs_but_the_token_fetch() {
    let detail = parked_detail(at("2026-09-19", 10, 0), &Holidays::none(), 80_000);

    assert!(detail.contains("not a trading day"), "{detail}");
    assert!(detail.contains("closed, weekend"), "{detail}");
    assert!(
        detail.contains("nothing runs but the token fetch"),
        "{detail}"
    );
    assert!(detail.contains("2026-09-21"), "{detail}");
}

#[test]
fn a_special_holiday_is_parked_the_same_way() {
    let holidays = Holidays::from_day_numbers([day_number_of("2026-09-21").unwrap()]);

    let detail = parked_detail(at("2026-09-21", 10, 0), &holidays, 80_000);

    assert!(detail.contains("closed, holiday"), "{detail}");
    assert!(detail.contains("2026-09-22"), "{detail}");
}

#[test]
fn a_trading_day_after_the_cut_is_still_parked_for_the_cut_not_the_calendar() {
    let detail = parked_detail(at("2026-09-21", 16, 0), &Holidays::none(), 60_000);

    assert!(detail.contains("the feed window closed at"), "{detail}");
    assert!(!detail.contains("not a trading day"), "{detail}");
}

#[tokio::test(start_paused = true)]
async fn a_parked_engine_starts_again_the_moment_the_calendar_changes() {
    let engine = EngineState::new();
    let parked = {
        let engine = engine.clone();
        tokio::spawn(async move { park(&engine, "parked".to_owned(), 86_400).await })
    };
    tokio::time::sleep(Duration::from_secs(3_600)).await;
    assert!(
        !parked.is_finished(),
        "a parked engine woke without the day arriving or the calendar changing"
    );

    engine.calendar_changed_in_memory();
    tokio::time::sleep(Duration::from_millis(10)).await;

    assert!(
        parked.is_finished(),
        "a special session set for today left the engine asleep until tomorrow's login"
    );
}

#[tokio::test(start_paused = true)]
async fn a_parked_engine_wakes_for_the_next_login_window_on_its_own() {
    let engine = EngineState::new();
    let parked = {
        let engine = engine.clone();
        tokio::spawn(async move { park(&engine, "parked".to_owned(), 7_200).await })
    };

    tokio::time::sleep(Duration::from_secs(7_199)).await;
    assert!(!parked.is_finished());
    tokio::time::sleep(Duration::from_secs(2)).await;

    assert!(parked.is_finished());
}

#[tokio::test(start_paused = true)]
async fn with_no_algorithm_on_the_engine_waits_until_one_is_switched_on() {
    use crate::control::algorithms::{AlgorithmSettings, Algorithms};
    let engine = EngineState::new();
    let off = Algorithms {
        box_arbitrage: AlgorithmSettings {
            on: false,
            ..Algorithms::default().box_arbitrage
        },
    };
    engine.algorithms_in_memory(off);
    let parked = {
        let engine = engine.clone();
        tokio::spawn(async move { park_unused(&engine).await })
    };
    tokio::time::sleep(Duration::from_secs(86_400)).await;
    assert!(
        !parked.is_finished(),
        "an engine with no algorithm on prepared a universe anyway"
    );

    engine.algorithms_in_memory(off);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(
        !parked.is_finished(),
        "a change that left every algorithm off woke the engine"
    );
    assert_eq!(engine.snapshot().detail, UNUSED_DETAIL);

    engine.algorithms_in_memory(Algorithms::default());
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(
        parked.is_finished(),
        "switching an algorithm on left the engine asleep"
    );
}
