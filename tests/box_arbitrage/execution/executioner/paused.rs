use super::retrying::{next_attempt, retry_of, thin_order, waiting};
use super::*;
use crate::box_arbitrage::execution::orders::RetryPaused;
use crate::box_arbitrage::execution::rewind::RewindReason;

const PAUSED_UNTIL: i64 = 1_790_000_005_000;

fn paused(intent: &Arc<str>, attempt: u32) -> Command {
    Command::RetryPaused(RetryPaused {
        intent: Arc::clone(intent),
        attempt,
        until_ms: PAUSED_UNTIL,
    })
}

#[tokio::test]
async fn a_retry_held_by_a_quote_pause_keeps_the_box_waiting_and_goes_out_after_it() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let attempt = next_attempt(&mut bench);
    let retried = bench.executioner.report().stats.retries;

    bench.executioner.accept(paused(&intent, attempt)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries_paused, 1);
    assert_eq!(
        stats.entries_aborted, 0,
        "a pause is not a reason to rewind"
    );
    let held = waiting(&mut bench);
    assert!(held.awaiting_retry);
    assert_eq!(
        held.retry_paused_until_ms,
        Some(PAUSED_UNTIL),
        "the watcher is told how long to wait before it asks again"
    );

    bench
        .executioner
        .accept(retry_of(&intent, attempt, entry_book()[1].depth))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.retries,
        retried + 1,
        "the same round goes out once the pause is over"
    );
    assert_eq!(stats.requotes, 1);
    assert_eq!(stats.entries_established, 1);
}

#[tokio::test]
async fn a_pause_for_a_round_that_is_not_awaited_changes_nothing() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let stale = next_attempt(&mut bench) + 1;

    bench.executioner.accept(paused(&intent, stale)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries_stale, 1);
    assert_eq!(stats.retries_paused, 0);
    assert_eq!(waiting(&mut bench).retry_paused_until_ms, None);
}

#[tokio::test]
async fn a_pause_that_meets_a_drain_rewinds_rather_than_waiting() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let attempt = next_attempt(&mut bench);
    bench.authority.send_replace(Authority {
        entries_open: false,
        ..running()
    });

    bench.executioner.accept(paused(&intent, attempt)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries_paused, 0);
    assert_eq!(stats.retries_wound_down, 1);
    assert_eq!(stats.entries_aborted, 1, "the wait never outlives the day");
    assert_eq!(
        bench
            .executioner
            .book
            .get(&intent)
            .and_then(|held| held.detail.clone()),
        Some(RewindReason::WoundDown.detail())
    );
}
