use super::live::{live_bench, read_of};
use super::retrying::{retry_of, thin_order, waiting};
use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::executioner::reconcile::REWOUND_AFTER_RESTART;
use crate::box_arbitrage::execution::records::Event;
use crate::box_arbitrage::execution::support::{ScriptedVenue, broker_says};
use crate::box_arbitrage::execution::venue::Venue;
use crate::dhan::orders::reply::Status;

async fn reopened(path: std::path::PathBuf, venue: Option<Arc<dyn Venue>>) -> Executioner {
    let (published, _exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_authority, guard) = watch::channel(running());
    let (mut restarted, _) = Executioner::open(DAY, path, venue, guard, published, Vec::new())
        .await
        .expect("the journal reopens");
    restarted.now_seconds = mid_morning;
    restarted
}

fn aborted_detail(restarted: &Executioner) -> Option<String> {
    let bytes = std::fs::read(restarted.journal.path()).expect("the journal reads");
    crate::box_arbitrage::execution::journal::replay(&bytes)
        .expect("it replays")
        .records
        .into_iter()
        .find_map(|record| match record.event {
            Event::Aborted(aborted) => Some(aborted.detail),
            _ => None,
        })
}

#[tokio::test]
async fn a_paper_entry_awaiting_its_retry_at_a_restart_is_rewound_and_its_fills_unwound() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let mut restarted = reopened(bench.executioner.journal.path().to_owned(), None).await;

    let unresolved = restarted
        .reconcile(Some(DHAN_NSE_OPTIONS))
        .await
        .expect("the restart resolves");

    assert!(unresolved.is_empty(), "{unresolved:?}");
    let held = restarted.book.get(&intent).expect("still on the book");
    assert_eq!(
        held.state,
        BoxState::NeedsIntervention,
        "aborted with its fills as residual, which the watcher unwinds without asking"
    );
    assert!(held.residual_units().iter().any(|units| *units > 0));
    assert_eq!(
        aborted_detail(&restarted).as_deref(),
        Some(REWOUND_AFTER_RESTART)
    );
    let stats = restarted.report().stats;
    assert_eq!((stats.rewinds, stats.entries_aborted), (1, 1));

    restarted
        .accept(retry_of(&intent, 1, entry_book()[1].depth))
        .await;
    assert_eq!(
        restarted.report().stats.retries,
        0,
        "the order that allowed a retry did not survive the restart"
    );
    drop(bench.scratch);
}

async fn one_buy_filled() -> (Bench, Arc<ScriptedVenue>) {
    let (mut bench, venue) = live_bench().await;
    let mut order = crate::box_arbitrage::execution::walkthrough::order(&entry_book())
        .expect("the fixture prices");
    order.execution.retry_attempts = Some(1);
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;
    let first = venue.placed()[0].clone();
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            &first,
            Status::Traded,
            first.quantity_units,
            Some(first.limit_units),
        ))))
        .await;
    (bench, venue)
}

#[tokio::test]
async fn a_live_entry_whose_other_buy_ended_while_down_is_rewound_on_the_restart() {
    let (bench, venue) = one_buy_filled().await;
    let second = venue.placed()[1].clone();
    venue.answer_read(read_of(&second, Status::Cancelled, 0, None));
    let shared: Arc<dyn Venue> = venue.clone();
    let mut restarted = reopened(bench.executioner.journal.path().to_owned(), Some(shared)).await;

    let unresolved = restarted
        .reconcile(Some(DHAN_NSE_OPTIONS))
        .await
        .expect("the reads apply");

    assert!(unresolved.is_empty(), "{unresolved:?}");
    let held = restarted
        .book
        .iter()
        .next()
        .expect("the box is on the book");
    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(
        venue.placed().len(),
        2,
        "no sell ever went, so the residual is one long option"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_live_entry_leg_still_working_at_the_restart_is_cancelled_before_the_rewind() {
    let (bench, venue) = one_buy_filled().await;
    let second = venue.placed()[1].clone();
    venue.answer_read(read_of(&second, Status::Pending, 0, None));
    let shared: Arc<dyn Venue> = venue.clone();
    let mut restarted = reopened(bench.executioner.journal.path().to_owned(), Some(shared)).await;

    let unresolved = restarted
        .reconcile(Some(DHAN_NSE_OPTIONS))
        .await
        .expect("the reads apply");

    assert_eq!(
        venue.cancelled.lock().expect("unpoisoned").len(),
        1,
        "the working buy is cancelled, as a rewind cancels"
    );
    assert_eq!(
        unresolved.len(),
        1,
        "Dhan still reads it working, so the box waits rather than guessing: {unresolved:?}"
    );
    drop(bench.scratch);
}
