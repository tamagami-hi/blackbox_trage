use super::live::{live_bench, read_of};
use super::retrying::{next_attempt, retry_of, thin_order, waiting};
use super::*;
use crate::box_arbitrage::execution::support::broker_says;
use crate::dhan::orders::reply::Status;

const MID_MORNING_MINUTE: i64 = 10 * 60;

fn draining() -> Authority {
    Authority {
        entries_open: false,
        ..running()
    }
}

fn a_minute_later() -> i64 {
    mid_morning() + 60
}

#[tokio::test]
async fn a_retry_that_arrives_while_the_engine_drains_rewinds_the_partial_entry() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let attempt = next_attempt(&mut bench);
    let retried = bench.executioner.report().stats.retries;
    bench.authority.send_replace(draining());

    bench
        .executioner
        .accept(retry_of(&intent, attempt, entry_book()[1].depth))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.retries, retried,
        "no leg is placed again while draining"
    );
    assert_eq!(stats.retries_wound_down, 1);
    assert_eq!(
        stats.entries_aborted, 1,
        "the partial entry is rewound, so its residual is unwound"
    );
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
}

#[tokio::test]
async fn a_partial_entry_past_the_close_by_rewinds_instead_of_awaiting_a_retry() {
    let mut bench = bench().await;
    let mut order = thin_order(2);
    order.execution.close_by_ist_minute = MID_MORNING_MINUTE;
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.entries_aborted, 1,
        "the close-by minute itself counts"
    );
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
}

#[tokio::test]
async fn a_partial_entry_before_the_close_by_still_awaits_its_retry() {
    let mut bench = bench().await;
    let mut order = thin_order(2);
    order.execution.close_by_ist_minute = MID_MORNING_MINUTE + 1;
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;

    assert_eq!(bench.executioner.report().stats.entries_aborted, 0);
    assert!(waiting(&mut bench).awaiting_retry);
}

#[tokio::test]
async fn a_retry_that_arrives_after_the_close_by_rewinds_the_partial_entry() {
    let mut bench = bench().await;
    let mut order = thin_order(2);
    order.execution.close_by_ist_minute = MID_MORNING_MINUTE + 1;
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;
    let intent = waiting(&mut bench).intent;
    let attempt = next_attempt(&mut bench);
    let retried = bench.executioner.report().stats.retries;
    bench.executioner.now_seconds = a_minute_later;

    bench
        .executioner
        .accept(retry_of(&intent, attempt, entry_book()[1].depth))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries, retried);
    assert_eq!(stats.retries_wound_down, 1);
    assert_eq!(stats.entries_aborted, 1);
}

#[tokio::test]
async fn a_live_leg_that_fails_during_a_drain_rewinds_rather_than_awaiting_a_retry() {
    let (mut bench, venue) = live_bench().await;
    let mut order = crate::box_arbitrage::execution::walkthrough::order(&entry_book())
        .expect("the fixture prices");
    order.execution.retry_attempts = Some(1);
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..draining()
    });
    let first = venue.placed()[0].clone();
    let mut read = read_of(&first, Status::Rejected, 0, None);
    read.reason = Some("Order price is outside the price band".to_owned());
    venue.answer_read(read);

    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            &first,
            Status::Rejected,
            0,
            None,
        ))))
        .await;

    assert_eq!(
        venue.cancelled.lock().expect("unpoisoned").len(),
        1,
        "a retryable rejection during a drain rewinds: the other working buy is cancelled"
    );
    assert!(
        bench
            .exposure
            .borrow_and_update()
            .unconfirmed
            .iter()
            .all(|held| !held.awaiting_retry)
    );
}
