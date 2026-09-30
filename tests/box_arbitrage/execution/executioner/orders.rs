use super::*;
use crate::box_arbitrage::execution::support::ScriptedVenue;
use crate::box_arbitrage::execution::throttle::OrderMeter;
use crate::box_arbitrage::execution::venue::Venue;

async fn live() -> (Bench, Arc<ScriptedVenue>) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let venue = Arc::new(ScriptedVenue::default());
    let shared: Arc<dyn Venue> = venue.clone();
    let (bench, _) = bench_at(path, scratch, Placer::Live(shared)).await;
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    (bench, venue)
}

#[tokio::test]
async fn an_entry_without_room_for_its_own_exit_is_refused_before_anything_is_journaled() {
    let (mut bench, _) = live().await;
    bench.executioner.session.orders = OrderMeter::with_room(7);
    let records_before = bench.executioner.report().stats.journal_records;

    bench.executioner.accept(entry(&entry_book())).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.commands_refused_order_day, 1);
    assert_eq!(stats.entries_accepted, 0);
    assert_eq!(stats.journal_records, records_before);
    assert_eq!(stats.open_boxes, 0);
    drop(bench.scratch);
}

#[tokio::test]
async fn every_live_leg_sent_is_counted_against_the_day() {
    let (mut bench, venue) = live().await;
    bench.executioner.session.orders = OrderMeter::with_room(8);
    bench.executioner.accept(entry(&entry_book())).await;

    assert_eq!(venue.placed().len(), 2);
    assert_eq!(
        bench.executioner.session.orders.room_today(),
        6,
        "the two buys went; the sells wait for their fills (ENT-2), and six remain"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_paper_leg_spends_none_of_dhans_daily_orders() {
    let mut bench = bench().await;
    bench.executioner.session.orders = OrderMeter::with_room(7);
    bench.executioner.accept(entry(&entry_book())).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.entries_established, 1,
        "paper is not refused for a cap only Dhan's orders count against"
    );
    assert_eq!(stats.commands_refused_order_day, 0);
    assert_eq!(
        bench.executioner.session.orders.room_today(),
        7,
        "the broker node and the day's cap count real orders only"
    );
    drop(bench.scratch);
}
