use super::*;
use crate::execution::throttle::OrderMeter;

#[tokio::test]
async fn an_entry_without_room_for_its_own_exit_is_refused_before_anything_is_journaled() {
    let mut bench = bench().await;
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
async fn every_leg_sent_is_counted_against_the_day() {
    let mut bench = bench().await;
    bench.executioner.session.orders = OrderMeter::with_room(8);
    bench.executioner.accept(entry(&entry_book())).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_established, 1);
    assert_eq!(
        bench.executioner.session.orders.room_today(),
        4,
        "four legs went, and four remain for the exit"
    );
    drop(bench.scratch);
}
