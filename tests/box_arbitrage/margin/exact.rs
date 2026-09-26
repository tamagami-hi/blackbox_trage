use std::sync::Arc;

use super::*;
use crate::box_arbitrage::execution::orders::Command;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;

#[derive(Default)]
struct Scripted {
    asked: std::sync::Mutex<u32>,
    quoted: std::sync::Mutex<u32>,
}

impl Measure for Scripted {
    fn measure<'call>(&'call self, _: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        *self.asked.lock().expect("unpoisoned") += 1;
        Box::pin(async { Exact::Measured(Money::from_rupees(99_999)) })
    }
}

impl Quote for Scripted {
    fn quote(&self, _: [i32; BOX_LEGS]) -> BoxFuture<'_, Quoted> {
        *self.quoted.lock().expect("unpoisoned") += 1;
        let book = entry_book();
        Box::pin(async move { Quoted::Depths(Box::new(std::array::from_fn(|at| book[at].depth))) })
    }
}

fn admitted(headroom_rupees: i64) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.margin.headroom = Some(Money::from_rupees(headroom_rupees));
    placed.budgets.entry_gate = placed.proposal.expected_net;
    placed
}

#[test]
fn an_exact_figure_within_the_headroom_replaces_the_cached_reservation() {
    let placed = admitted(50_000);
    let cached = placed.margin.cached;

    let Command::Enter(entry) = settle(placed, &Exact::Measured(Money::from_rupees(41_250))) else {
        panic!("an affordable exact figure lets the box through");
    };
    assert_eq!(entry.margin.amount, Money::from_rupees(41_250));
    assert_eq!(entry.margin.basis, MarginBasis::Exact);
    assert_eq!(
        entry.margin.cached, cached,
        "the cached figure is kept beside it"
    );
}

#[test]
fn an_exact_figure_over_the_headroom_aborts_the_box_before_the_executioner() {
    let Command::MarginRefused(refusal) = settle(
        admitted(40_000),
        &Exact::Measured(Money::from_rupees(41_250)),
    ) else {
        panic!("an unaffordable exact figure must not reach the executioner as an entry");
    };
    assert_eq!(refusal.exact, Money::from_rupees(41_250));
    assert_eq!(refusal.headroom, Money::from_rupees(40_000));
}

#[test]
fn an_unmeasured_exact_figure_leaves_the_cached_reservation_standing() {
    let placed = admitted(40_000);
    let cached = placed.margin.amount;
    let Command::Enter(entry) = settle(placed, &Exact::Unmeasured("timed out".to_owned())) else {
        panic!("the cached figure was reserved at the signal and still stands");
    };
    assert_eq!(entry.margin.amount, cached);
    assert_eq!(entry.margin.basis, MarginBasis::Estimated);
}

#[test]
fn the_exact_request_names_the_whole_box_at_its_own_quantity_and_limits() {
    let placed = admitted(50_000);
    let key = key_of(&placed);
    assert_eq!(key.contract_ids, placed.proposal.identity.security_ids);
    assert_eq!(key.quantity, placed.proposal.quantity.units());
    assert_eq!(
        key.limit_units,
        std::array::from_fn(|at| placed.proposal.legs[at].limit.units())
    );
}

#[tokio::test]
async fn the_stage_passes_every_command_on_in_order_and_prices_only_entries() {
    let (inbound_send, inbound) = mpsc::channel(8);
    let (outbound, mut received) = mpsc::channel(8);
    let scripted = Arc::new(Scripted::default());
    let measuring = Arc::clone(&scripted);
    let stage = tokio::spawn(async move {
        forward(inbound, outbound, measuring.as_ref(), |_| {}).await;
    });

    for (ticket, command) in [
        (1, Command::Enter(Box::new(admitted(50_000)))),
        (2, Command::RequestUnwind(Arc::from("2026-09-23-000001"))),
        (3, Command::Enter(Box::new(admitted(200_000)))),
    ] {
        inbound_send
            .send(Ticketed { ticket, command })
            .await
            .expect("the stage is listening");
    }
    drop(inbound_send);

    let mut seen = Vec::new();
    while let Some(queued) = received.recv().await {
        seen.push((queued.ticket, queued.command.label()));
    }
    stage.await.expect("the stage finishes");
    assert_eq!(
        seen,
        vec![
            (1, "exact margin refusal"),
            (2, "unwind request"),
            (3, "enter")
        ],
        "tickets keep their order so the watcher's in-flight ledger stays true"
    );
    assert_eq!(
        *scripted.asked.lock().expect("unpoisoned"),
        2,
        "only entries are priced"
    );
    assert_eq!(
        *scripted.quoted.lock().expect("unpoisoned"),
        2,
        "every entry is confirmed on Dhan's quote before its margin is measured"
    );
}
