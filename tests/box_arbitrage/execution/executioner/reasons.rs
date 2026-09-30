use super::live::{live_bench, read_of};
use super::retrying::{retry_of, thin_order, waiting};
use super::*;
use crate::box_arbitrage::execution::rewind::{PricedOn, RewindReason};
use crate::box_arbitrage::execution::support::broker_says;
use crate::dhan::orders::reply::Status;

fn journalled_detail(bench: &Bench, intent: &str) -> String {
    bench
        .executioner
        .book
        .get(intent)
        .and_then(|held| held.detail.clone())
        .unwrap_or_default()
}

fn only_box(bench: &Bench) -> String {
    bench
        .executioner
        .book
        .iter()
        .next()
        .expect("the box is on the book")
        .intent()
        .to_owned()
}

#[tokio::test]
async fn an_entry_that_allows_no_retry_says_its_retries_are_spent() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(0))))
        .await;
    let intent = only_box(&bench);
    assert_eq!(bench.executioner.report().stats.entries_aborted, 1);
    assert_eq!(
        journalled_detail(&bench, &intent),
        RewindReason::RetriesSpent { allowed: 0 }.detail()
    );
}

#[tokio::test]
async fn an_entry_whose_last_retry_came_up_short_says_its_retries_are_spent() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;
    let intent = waiting(&mut bench).intent;
    bench
        .executioner
        .accept(retry_of(&intent, 1, thin_book()[1].depth))
        .await;
    assert_eq!(bench.executioner.report().stats.entries_aborted, 1);
    let detail = journalled_detail(&bench, &intent);
    assert!(
        detail.starts_with("retries spent: all 1 retries"),
        "{detail}"
    );
}

#[tokio::test]
async fn a_retry_that_arrives_while_draining_says_the_engine_is_winding_down() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    bench.authority.send_replace(Authority {
        entries_open: false,
        ..running()
    });
    bench
        .executioner
        .accept(retry_of(&intent, 1, entry_book()[1].depth))
        .await;
    assert_eq!(bench.executioner.report().stats.retries_wound_down, 1);
    assert_eq!(
        journalled_detail(&bench, &intent),
        RewindReason::WoundDown.detail()
    );
}

#[tokio::test]
async fn an_entry_that_ends_short_past_its_close_by_says_the_engine_is_winding_down() {
    let mut bench = bench().await;
    let mut late = thin_order(2);
    late.execution.close_by_ist_minute = 10 * 60;
    bench
        .executioner
        .accept(Command::Enter(Box::new(late)))
        .await;
    let intent = only_box(&bench);
    assert_eq!(bench.executioner.report().stats.entries_aborted, 1);
    assert_eq!(
        journalled_detail(&bench, &intent),
        RewindReason::WoundDown.detail(),
        "no retry is due past the close-by, and the journal says why rather than naming a refusal"
    );
}

#[tokio::test]
async fn a_rewind_the_watcher_orders_is_journalled_with_its_reason() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let why = RewindReason::Disappeared {
        net: Money::from_rupees(812),
        on: PricedOn::Quote,
    };
    bench
        .executioner
        .accept(Command::Rewind(Arc::clone(&intent), why))
        .await;
    let detail = journalled_detail(&bench, &intent);
    assert_eq!(detail, why.detail());
    assert!(
        detail.starts_with("box disappeared: at Dhan's quote") && detail.contains("812.00"),
        "{detail}"
    );
}

#[tokio::test]
async fn a_live_leg_refused_by_the_broker_says_refused() {
    let (mut bench, venue) = live_bench().await;
    let mut placed = crate::box_arbitrage::execution::walkthrough::order(&entry_book())
        .expect("the fixture prices");
    placed.execution.retry_attempts = Some(2);
    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;
    let buys = venue.placed();
    let (refused, open) = (&buys[0], &buys[1]);
    venue.answer_read(read_of(open, Status::Cancelled, 0, None));
    let mut update = broker_says(refused, Status::Rejected, 0, None);
    update.reason = Some("RMS: Margin Exceeds".to_owned());

    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(update)))
        .await;

    let intent = only_box(&bench);
    assert_eq!(bench.executioner.report().stats.entries_aborted, 1);
    assert_eq!(
        journalled_detail(&bench, &intent),
        RewindReason::Refused.detail(),
        "a refusal is not retried, whatever retry_attempts allows"
    );
    drop(bench.scratch);
}
