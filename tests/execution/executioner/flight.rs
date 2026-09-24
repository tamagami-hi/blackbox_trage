use super::*;
use crate::execution::line::Ticketed;

#[tokio::test]
async fn an_exit_that_fills_some_legs_offsets_them_and_prices_what_they_cost() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let held = bench.exposure.borrow_and_update().positions[0].clone();
    let Command::Exit(mut order) = closing_order(&held.intent, &held.position) else {
        panic!("the fixture builds an exit");
    };
    order.quotes[2] = crate::dhan_api::feed_packets::Depth::default();
    bench.executioner.accept(Command::Exit(order)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.exits_accepted, 1);
    assert_eq!(stats.exits_settled, 0);
    assert_eq!(stats.failures, 0);
    assert_eq!(stats.unresolved_boxes, 1);

    let quantity = held.position.quantity.units();
    let record = bench
        .executioner
        .book
        .get(&held.intent)
        .expect("the box is on the book");
    assert_eq!(
        record.state,
        crate::execution::boxes::BoxState::NeedsIntervention
    );
    assert_eq!(record.residual_units(), [0, 0, quantity, 0]);
    let closed = record.exit.as_ref().expect("the exit attempt is kept");
    let priced = crate::execution::driver::charges_of(
        &DHAN_NSE_OPTIONS,
        closed
            .legs
            .iter()
            .map(|leg| (leg.intent.side, leg.turnover)),
    )
    .expect("the filled legs price");
    assert!(priced > Money::ZERO);
    assert_eq!(record.unwind_charges, priced);

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(exposure.residual.len(), 1);
    assert_eq!(exposure.residual[0].residual_units, [0, 0, quantity, 0]);
    drop(bench.scratch);
}

#[tokio::test]
async fn a_processed_ticket_is_published_with_the_outcome_it_produced() {
    let mut bench = bench().await;
    bench
        .executioner
        .take(Ticketed {
            ticket: 7,
            command: entry(&entry_book()),
        })
        .await;

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(exposure.processed, 7);
    assert_eq!(
        exposure.positions.len(),
        1,
        "the frame that says ticket 7 is done must already carry what it did"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_box_still_establishing_is_held_from_entry_and_never_monitored_for_exit() {
    use crate::execution::records::BoxPhase;
    use crate::execution::support::{INTENT, dispatched, entry as intent_of, record};

    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let establishing = intent_of(45_000);
    let key = establishing.box_key.clone();
    let mut framed = String::new();
    for written in [
        record(1, Event::EntryIntent(establishing)),
        record(2, dispatched(0, BoxPhase::Entry)),
    ] {
        framed.push_str(&crate::execution::journal::frame(&written).expect("the record encodes"));
    }
    tokio::fs::write(&path, framed)
        .await
        .expect("the journal lands");

    let (mut bench, _) = bench_at(path, scratch, Mode::Paper).await;
    let exposure = bench.exposure.borrow_and_update().clone();
    assert!(
        exposure.positions.is_empty(),
        "an unresolved entry must not reach the Watcher's exit monitor"
    );
    assert!(exposure.is_live(&key), "and it must not be proposed again");
    assert!(
        exposure.residual.is_empty(),
        "nor is it a residual to unwind"
    );
    assert_eq!(bench.committed.borrow().len(), 1);

    let position = crate::strategy::box_math::OpenBox {
        direction: crate::strategy::box_math::Direction::Long,
        width_units: 50_000_000,
        quantity: crate::strategy::money::Quantity::from_units(100).expect("a usable quantity"),
        filled_debit: Money::from_rupees(47_760),
        gross_edge_at_entry: Money::from_rupees(2_240),
        expected_net_at_entry: Money::from_rupees(1_486),
        entry_charges_incurred: Money::from_rupees(153),
    };
    bench
        .executioner
        .accept(closing_order(INTENT, &position))
        .await;
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.exits_accepted, 0);
    assert_eq!(stats.exits_refused_unknown, 1);
    assert_eq!(stats.failures, 0);
    drop(bench.scratch);
}
