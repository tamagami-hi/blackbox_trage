use super::live::live_bench;
use super::*;
use crate::box_arbitrage::execution::orders::EntryOrder;

const STRIKE_STEP_UNITS: i64 = 100 * 100_000;

fn on_another_pair(symbol: &str) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    let identity = &mut placed.proposal.identity;
    identity.symbol = symbol.to_owned();
    identity.lower_strike_units += STRIKE_STEP_UNITS;
    identity.upper_strike_units += STRIKE_STEP_UNITS;
    identity.security_ids = identity.security_ids.map(|id| id + 100);
    identity.box_key = format!(
        "{symbol}|{}|{}|{}|long",
        identity.expiry, identity.lower_strike_units, identity.upper_strike_units
    );
    for (leg, id) in placed.proposal.legs.iter_mut().zip(identity.security_ids) {
        leg.security_id = id;
    }
    placed
}

#[tokio::test]
async fn an_entry_on_an_underlying_whose_box_is_still_legging_in_is_refused() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let placed = venue.placed().len();

    bench
        .executioner
        .accept(Command::Enter(Box::new(on_another_pair("WALKTHROUGH"))))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_refused_unsettled, 1);
    assert_eq!(stats.entries_accepted, 1);
    assert_eq!(
        venue.placed().len(),
        placed,
        "nothing is placed for the second box"
    );
    assert!(
        bench
            .exposure
            .borrow_and_update()
            .unsettled
            .contains("WALKTHROUGH"),
        "the watcher is told, so it spends no quote on that underlying"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn an_entry_beside_a_complete_box_on_the_same_underlying_is_admitted() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    assert_eq!(bench.executioner.report().stats.open_boxes, 1);

    bench
        .executioner
        .accept(Command::Enter(Box::new(on_another_pair("WALKTHROUGH"))))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.entries_refused_unsettled, 0,
        "a locked box does not block"
    );
    assert_eq!(stats.entries_established, 2);
    drop(bench.scratch);
}

#[tokio::test]
async fn an_entry_on_another_underlying_goes_while_one_is_mid_way() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let placed = venue.placed().len();

    bench
        .executioner
        .accept(Command::Enter(Box::new(on_another_pair("ELSEWHERE"))))
        .await;

    assert_eq!(bench.executioner.report().stats.entries_accepted, 2);
    assert_eq!(venue.placed().len(), placed + 2, "its two buys go");
    drop(bench.scratch);
}

fn stock_option(allowed: bool) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.proposal.identity.stock_option = true;
    placed.execution.stock_options_live = allowed;
    placed
}

#[tokio::test]
async fn a_live_entry_on_a_stock_option_is_refused_unless_the_profile_lets_stock_options_in() {
    let (mut bench, venue) = live_bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(stock_option(false))))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_refused_stock_option, 1);
    assert_eq!(stats.entries_accepted, 0);
    assert!(venue.placed().is_empty(), "no order reaches Dhan");

    bench
        .executioner
        .accept(Command::Enter(Box::new(stock_option(true))))
        .await;
    assert_eq!(bench.executioner.report().stats.entries_accepted, 1);
    drop(bench.scratch);
}

#[tokio::test]
async fn a_paper_entry_on_a_stock_option_is_accepted_whatever_the_switch() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(stock_option(false))))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_accepted, 1);
    assert_eq!(stats.entries_refused_stock_option, 0);
}
