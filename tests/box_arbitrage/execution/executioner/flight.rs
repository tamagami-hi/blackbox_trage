use super::*;
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::records::Event;

#[tokio::test]
async fn an_exit_that_fills_some_legs_offsets_them_and_prices_what_they_cost() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let held = bench.exposure.borrow_and_update().positions[0].clone();
    let Command::Exit(mut order) = closing_order(&held.intent, &held.position) else {
        panic!("the fixture builds an exit");
    };
    order.quotes[2] = crate::dhan::feed_packets::Depth::default();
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
        crate::box_arbitrage::execution::boxes::BoxState::NeedsIntervention
    );
    assert_eq!(record.residual_units(), [0, 0, quantity, 0]);
    let closed = record.exit.as_ref().expect("the exit attempt is kept");
    let priced = crate::box_arbitrage::execution::driver::charges_of(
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
    assert_eq!(
        exposure.positions[0].expiry_day,
        crate::market::clock::day_number_of(&identity().expiry).ok(),
        "the Watcher needs the expiry to know when the safety window opens"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_box_still_establishing_is_held_from_entry_and_never_monitored_for_exit() {
    use crate::box_arbitrage::execution::records::BoxPhase;
    use crate::box_arbitrage::execution::support::{
        INTENT, dispatched, entry as intent_of, record,
    };

    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let establishing = intent_of(45_000);
    let key = establishing.box_key.clone();
    let mut framed = String::new();
    for written in [
        record(1, Event::EntryIntent(Box::new(establishing))),
        record(2, dispatched(0, BoxPhase::Entry)),
    ] {
        framed.push_str(
            &crate::box_arbitrage::execution::journal::frame(&written).expect("the record encodes"),
        );
    }
    tokio::fs::write(&path, framed)
        .await
        .expect("the journal lands");

    let (mut bench, _) = bench_at(path, scratch, Placer::Paper).await;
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
    assert_eq!(bench.committed().len(), 1);

    let position = crate::box_arbitrage::strategy::box_math::OpenBox {
        direction: crate::box_arbitrage::strategy::box_math::Direction::Long,
        width_units: 50_000_000,
        quantity: crate::common::money::Quantity::from_units(100).expect("a usable quantity"),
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

#[tokio::test]
async fn the_watcher_budget_follows_an_entry_and_its_close_as_the_profile_says() {
    use crate::box_arbitrage::strategy::selector::ScanBand;
    use crate::box_arbitrage::watcher::scheduler::Watcher;
    use crate::box_arbitrage::watcher::support::{box_ladder, config, snapshot_with};
    use crate::control::profiles::{MarginSettings, MarginSource};

    let mut bench = bench().await;
    let watcher_for = |raise: bool, bench: &Bench| {
        Watcher::new(
            config(ScanBand::Two, true, 1_200),
            MarginSettings {
                entered_budget_paise: 10_000_000,
                authoritative_source: MarginSource::EnteredBudget,
                increase_with_realised_profit: raise,
                decrease_with_realised_loss: true,
                refresh_seconds: 0,
                pad_percent: Some(100),
            },
            bench.authority.subscribe(),
            bench.exposure.clone(),
            crate::box_arbitrage::execution::line::detached(),
        )
    };
    let mut raising = watcher_for(true, &bench);
    let mut holding = watcher_for(false, &bench);
    let snapshot = snapshot_with(3, 200, &box_ladder);
    let pass = |watcher: &mut Watcher| {
        let _ = watcher.evaluate_latest(
            &snapshot,
            None,
            std::time::Instant::now(),
            RunState::Running,
        );
        (watcher.committed_margin(), watcher.budget().effective)
    };

    assert_eq!(
        pass(&mut raising),
        (Some(Money::ZERO), Money::from_rupees(100_000))
    );

    bench.executioner.accept(entry(&entry_book())).await;
    assert_eq!(
        pass(&mut raising),
        (
            Some(Money::from_rupees(MARGIN_RUPEES)),
            Money::from_rupees(100_000)
        ),
        "placing the box commits its margin against the same budget"
    );

    let held = bench.exposure.borrow().positions[0].clone();
    bench
        .executioner
        .accept(closing_order(&held.intent, &held.position))
        .await;
    let realised = bench.executioner.report().stats.realised.realised_gains;
    assert_eq!(format_rupees(realised), "1676.01");
    assert_eq!(
        pass(&mut raising),
        (
            Some(Money::ZERO),
            Money::from_rupees(100_000).add(realised).expect("fits")
        ),
        "closing it releases the margin and the profit raises the budget"
    );
    assert_eq!(
        pass(&mut holding),
        (Some(Money::ZERO), Money::from_rupees(100_000)),
        "with the profile's raise switch off, the profit is kept out of the budget"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn an_established_box_reports_how_long_after_its_tick_it_was_established() {
    let mut bench = bench().await;
    let mut placed = order(&entry_book()).expect("the fixture prices");
    let tick_at = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_millis(5))
        .expect("the clock is past five milliseconds");
    placed.tick_at = Some(tick_at);
    bench
        .executioner
        .take(Ticketed {
            ticket: 1,
            command: Command::Enter(Box::new(placed)),
        })
        .await;

    let report = bench.executioner.report();
    assert_eq!(report.stats.entries_established, 1);
    assert_eq!(report.established.len(), 1);
    assert!(
        report.established[0] >= 5_000,
        "the sample runs from the tick, not from the command: {} µs",
        report.established[0]
    );
    assert!(
        bench.executioner.report().established.is_empty(),
        "a sample is handed over once"
    );

    let mut aborted = order(&entry_book()).expect("the fixture prices");
    let thin = thin_book();
    aborted.proposal.legs = std::array::from_fn(|at| {
        let mut leg = aborted.proposal.legs[at];
        leg.depth = thin[at].depth;
        leg
    });
    aborted.proposal.identity.box_key = "THIN|2026-10-29|1|2|long".to_owned();
    aborted.tick_at = Some(tick_at);
    bench
        .executioner
        .accept(Command::Enter(Box::new(aborted)))
        .await;
    assert!(
        bench.executioner.report().established.is_empty(),
        "an entry that did not establish is not a trade executed"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn one_box_is_held_against_the_budget_exactly_once_at_every_stage() {
    use crate::box_arbitrage::execution::line::CommandLine;
    use crate::box_arbitrage::strategy::selector::ScanBand;
    use crate::box_arbitrage::watcher::scheduler::Watcher;
    use crate::box_arbitrage::watcher::support::{box_ladder, config, snapshot_with};
    use crate::control::profiles::{MarginSettings, MarginSource};

    let mut bench = bench().await;
    let (line, mut queue) = CommandLine::new(8);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, 1_200),
        MarginSettings {
            entered_budget_paise: 10_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: true,
            decrease_with_realised_loss: true,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        bench.authority.subscribe(),
        bench.exposure.clone(),
        line.clone(),
    );
    let snapshot = snapshot_with(3, 200, &box_ladder);
    let held = |watcher: &mut Watcher| {
        let _ = watcher.evaluate_latest(
            &snapshot,
            None,
            std::time::Instant::now(),
            RunState::Running,
        );
        let committed = watcher.committed_margin().expect("the table reads");
        let in_flight = watcher.stats().in_flight_margin.expect("the flight reads");
        (committed, in_flight)
    };
    let margin = Money::from_rupees(MARGIN_RUPEES);

    assert_eq!(held(&mut watcher), (Money::ZERO, Money::ZERO));

    line.send(entry(&entry_book()));
    assert_eq!(
        held(&mut watcher),
        (Money::ZERO, margin),
        "queued: the Watcher holds it in flight and the book holds nothing"
    );

    bench
        .executioner
        .take(queue.try_recv().expect("the entry is queued"))
        .await;
    assert_eq!(
        held(&mut watcher),
        (margin, Money::ZERO),
        "placed: the book holds it and the flight lets it go in the same frame"
    );

    let position = bench.exposure.borrow().positions[0].clone();
    line.send(closing_order(&position.intent, &position.position));
    assert_eq!(
        held(&mut watcher),
        (margin, Money::ZERO),
        "an exit in flight adds nothing: the margin is still blocked until it settles"
    );

    bench
        .executioner
        .take(queue.try_recv().expect("the exit is queued"))
        .await;
    assert_eq!(held(&mut watcher), (Money::ZERO, Money::ZERO));
    let realised = bench.executioner.report().stats.realised.realised_gains;
    assert_eq!(
        watcher.budget().effective,
        Money::from_rupees(100_000).add(realised).expect("fits"),
        "closed: released once, and the profit returns to the budget once"
    );
    drop(bench.scratch);
}
