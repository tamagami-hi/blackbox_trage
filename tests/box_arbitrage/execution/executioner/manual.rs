use super::*;
use crate::box_arbitrage::strategy::box_math::ExitReason;

fn requested(intent: &str) -> Command {
    Command::RequestExit(Arc::from(intent))
}

fn open_intent(bench: &mut Bench) -> String {
    bench
        .exposure
        .borrow_and_update()
        .positions
        .first()
        .expect("a box is open")
        .intent
        .to_string()
}

#[tokio::test]
async fn an_exit_asked_for_on_an_open_box_is_published_for_the_watcher() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let intent = open_intent(&mut bench);

    bench.executioner.accept(requested(&intent)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.exits_requested, 1);
    assert_eq!(stats.exits_refused_request, 0);
    let exposure = bench.exposure.borrow_and_update().clone();
    assert!(
        exposure.exit_requested.iter().any(|held| **held == *intent),
        "the watcher reads the request from the published exposure, not from the route"
    );
    assert_eq!(
        bench.executioner.report().exit_requested,
        vec![intent],
        "the console is told which box is waiting to be closed"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn an_exit_asked_for_on_a_box_that_is_not_open_is_refused_and_counted() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(requested("2026-09-23-000404"))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.exits_refused_request, 1);
    assert_eq!(stats.exits_requested, 0);
    assert!(
        bench.exposure.borrow_and_update().exit_requested.is_empty(),
        "an unknown intent must never be published as requested"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn asking_twice_while_the_box_is_open_holds_one_request_not_two() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let intent = open_intent(&mut bench);

    bench.executioner.accept(requested(&intent)).await;
    bench.executioner.accept(requested(&intent)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        (stats.exits_requested, stats.exits_refused_request),
        (2, 0),
        "asking twice is harmless while the box is still open and nothing is in flight"
    );
    assert_eq!(
        bench.exposure.borrow_and_update().exit_requested.len(),
        1,
        "the set holds the intent once"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_requested_exit_journals_manual_settles_and_clears_the_request() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let intent = open_intent(&mut bench);
    bench.executioner.accept(requested(&intent)).await;

    let position = bench
        .exposure
        .borrow_and_update()
        .positions
        .first()
        .expect("a box is open")
        .position;
    let mut manual = closing_order(&intent, &position);
    if let Command::Exit(order) = &mut manual {
        order.reason = ExitReason::Manual;
        order.basis.forced = Forced::Manual;
    }
    bench.executioner.accept(manual).await;

    let report = bench.executioner.report();
    assert_eq!(report.stats.exits_accepted, 1);
    assert_eq!(report.stats.exits_settled, 1);
    assert_eq!(report.stats.open_boxes, 0);
    assert!(
        report.exit_requested.is_empty(),
        "the request is cleared once the box leaves open, so the button does not stay latched"
    );

    let written =
        tokio::fs::read_to_string(bench.scratch.path().join(format!("execution-{DAY}.jsonl")))
            .await
            .expect("the journal is readable");
    assert!(
        written.contains("\"reason\":\"manual\""),
        "the journal records the operator's reason: {written}"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_request_is_refused_while_the_engine_is_stopped() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let intent = open_intent(&mut bench);
    bench.authority.send_replace(Authority {
        killed: true,
        running: false,
        entries_open: false,
        live_permitted: false,
    });

    bench.executioner.accept(requested(&intent)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.commands_refused_stopped, 1,
        "a killed engine refuses the command before it reaches the book"
    );
    assert_eq!(stats.exits_requested, 0);
    drop(bench.scratch);
}

#[tokio::test]
async fn a_box_refused_on_exact_margin_is_published_so_admission_can_block_it() {
    use crate::box_arbitrage::execution::orders::{MarginHeld, MarginRefusal};
    use crate::box_arbitrage::margin::table::BoxKey;
    use crate::box_arbitrage::strategy::box_math::Direction;
    use crate::common::money::Money;
    use crate::control::profiles::ProductKind;

    let mut bench = bench().await;
    let held = |lower: i64, exact_rupees: i64, at_ms: i64| MarginHeld {
        key: BoxKey {
            symbol: Arc::from("NYKAA"),
            expiry: Arc::from("2026-09-29"),
            lower_strike_units: lower,
            upper_strike_units: lower + 5_000_000,
            direction: Direction::Short,
            product: ProductKind::Margin,
        },
        quantity_units: 1_200,
        exact: Money::from_rupees(exact_rupees),
        at_ms,
    };

    for (at, exact) in [(325_000_000, 250_450), (330_000_000, 251_000)] {
        bench
            .executioner
            .accept(Command::MarginRefused(Box::new(MarginRefusal {
                box_key: format!("NYKAA|{at}"),
                exact: Money::from_rupees(exact),
                headroom: Money::from_rupees(132_900),
                held: held(at, exact, 1_000),
            })))
            .await;
    }

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(
        exposure.margin_held.len(),
        2,
        "each refused box is carried to the watcher"
    );
    assert_eq!(
        bench
            .executioner
            .report()
            .stats
            .entries_refused_exact_margin,
        2
    );

    bench
        .executioner
        .accept(Command::MarginRefused(Box::new(MarginRefusal {
            box_key: "NYKAA|325000000".to_owned(),
            exact: Money::from_rupees(261_029),
            headroom: Money::from_rupees(132_900),
            held: held(325_000_000, 261_029, 9_000),
        })))
        .await;

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(
        exposure.margin_held.len(),
        2,
        "a second refusal of the same box at the same quantity replaces the first"
    );
    assert_eq!(
        exposure
            .margin_held
            .iter()
            .find(|entry| entry.key.lower_strike_units == 325_000_000)
            .map(|entry| (entry.exact, entry.at_ms)),
        Some((Money::from_rupees(261_029), 9_000)),
        "the newest measurement is the one admission reads"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_refusal_is_counted_by_its_own_reason_not_lumped_with_the_others() {
    use crate::box_arbitrage::execution::synthetic::entry_book;
    use crate::box_arbitrage::execution::walkthrough::order;
    use crate::box_arbitrage::margin::confirm::{refused, unmeasured, unread};

    let mut bench = bench().await;
    let placed = order(&entry_book()).expect("the fixture prices");
    for refusal in [
        refused(&placed, None, "it nets under its gate"),
        unread(&placed, None, "Dhan's quote could not be read"),
        unmeasured(&placed, 5_000, "its exact margin could not be measured"),
    ] {
        bench
            .executioner
            .accept(Command::QuoteRefused(refusal))
            .await;
    }

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_refused_quote, 1, "the price refusal");
    assert_eq!(stats.entries_unquoted, 1, "Dhan's quote unread");
    assert_eq!(
        stats.entries_margin_unmeasured, 1,
        "row 49: an entry held because its exact margin was not measured is counted apart, so the \
         console can tell it from a price the quote refused"
    );
}
