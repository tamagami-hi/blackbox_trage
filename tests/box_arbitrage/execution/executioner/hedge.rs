use super::*;

#[tokio::test]
async fn a_paper_entry_journals_both_buys_filled_before_either_sell_goes() {
    use crate::box_arbitrage::execution::records::Event;
    use crate::common::depth::Side;

    let mut bench = bench().await;
    let mut order = crate::box_arbitrage::execution::walkthrough::order(&entry_book())
        .expect("the fixture prices");
    order.execution.buy_first_dispatch = false;
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;
    assert_eq!(bench.executioner.report().stats.entries_established, 1);

    let path = bench.scratch.path().join(format!("execution-{DAY}.jsonl"));
    let bytes = std::fs::read(&path).expect("the journal was written");
    let records = crate::box_arbitrage::execution::journal::replay(&bytes)
        .expect("it replays")
        .records;
    let side_of = |leg: usize| match &records[0].event {
        Event::EntryIntent(intent) => intent.legs[leg].side,
        _ => unreachable!("the entry intent is the first record"),
    };
    let first_sell = records
        .iter()
        .position(|record| {
            matches!(&record.event, Event::Dispatched(sent) if side_of(sent.leg) == Side::Sell)
        })
        .expect("the sells went");
    let buy_fills = records
        .iter()
        .enumerate()
        .filter(|(_, record)| {
            matches!(&record.event, Event::Fill(fill) if side_of(fill.leg) == Side::Buy)
        })
        .map(|(at, _)| at)
        .collect::<Vec<_>>();
    assert!(!buy_fills.is_empty());
    assert!(
        buy_fills.iter().all(|at| *at < first_sell),
        "even with buy-first dispatch off, every buy fill is journalled before a sell is dispatched (ENT-2, ORD-6)"
    );
    drop(bench.scratch);
}
