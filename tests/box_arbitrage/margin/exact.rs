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

const PAUSED_UNTIL: i64 = 1_790_000_005_000;

#[derive(Default)]
struct Throttled {
    quoted: std::sync::Mutex<u32>,
    measured: std::sync::Mutex<u32>,
}

impl Measure for Throttled {
    fn measure<'call>(&'call self, _: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        *self.measured.lock().expect("unpoisoned") += 1;
        Box::pin(async { Exact::Measured(Money::from_rupees(1)) })
    }
}

impl Quote for Throttled {
    fn quote(&self, _: [i32; BOX_LEGS]) -> BoxFuture<'_, Quoted> {
        *self.quoted.lock().expect("unpoisoned") += 1;
        Box::pin(async {
            Quoted::Held {
                detail: "Dhan's quote answered HTTP 429 Too Many Requests".to_owned(),
                until_ms: PAUSED_UNTIL,
            }
        })
    }
}

fn retry_waiting() -> crate::box_arbitrage::execution::orders::RetryOrder {
    use crate::box_arbitrage::execution::orders::{RetryCheck, RetryOrder};
    use crate::box_arbitrage::execution::share::UnconfirmedBox;
    use crate::common::depth::Side;

    let held = UnconfirmedBox {
        intent: Arc::from("2026-09-28-000001"),
        security_ids: [70_001, 70_002, 70_003, 70_004],
        sides: [Side::Buy, Side::Sell, Side::Buy, Side::Sell],
        quantity_units: 100,
        filled_units: [100, 0, 100, 100],
        turnover: [Money::ZERO; BOX_LEGS],
        reference_turnover: [Money::from_rupees(1); BOX_LEGS],
        expected_net: Money::from_rupees(1_200),
        rewinding: false,
        awaiting_retry: true,
        retries: 0,
    };
    RetryOrder {
        intent: Arc::clone(&held.intent),
        attempt: 1,
        legs: [None; BOX_LEGS],
        check: RetryCheck {
            held,
            retry_percent: 95,
        },
    }
}

fn stream_update() -> Command {
    Command::BrokerUpdate(Box::new(crate::dhan::orders::updates::OrderUpdate {
        source: crate::dhan::orders::updates::Source::Stream,
        order_id: "broker-1".to_owned(),
        correlation: None,
        stated: crate::dhan::orders::reply::Stated::Known(
            crate::dhan::orders::reply::Status::Traded,
        ),
        quantity_units: Some(50),
        filled_units: Some(50),
        average_price_units: None,
        reason_code: None,
        reason: None,
    }))
}

#[tokio::test]
async fn a_throttled_quote_refuses_the_entry_as_unread_and_holds_it_until_the_pause_ends() {
    let (inbound_send, inbound) = mpsc::channel(8);
    let (outbound, mut received) = mpsc::channel(8);
    let stage = Arc::new(Throttled::default());
    let quoting = Arc::clone(&stage);
    let forwarding = tokio::spawn(async move {
        forward(inbound, outbound, quoting.as_ref(), |_| {}).await;
    });

    for (ticket, command) in [
        (1, Command::Enter(Box::new(admitted(500_000)))),
        (2, stream_update()),
    ] {
        inbound_send
            .send(Ticketed { ticket, command })
            .await
            .expect("the stage is listening");
    }
    drop(inbound_send);

    let mut seen = Vec::new();
    while let Some(queued) = received.recv().await {
        seen.push(queued);
    }
    forwarding.await.expect("the stage finishes");

    assert_eq!(
        seen.iter()
            .map(|queued| (queued.ticket, queued.command.label()))
            .collect::<Vec<(u64, &str)>>(),
        vec![(1, "quote refusal"), (2, "broker update")],
        "a broker update keeps its place behind a refused entry and is not dropped"
    );
    let Command::QuoteRefused(refusal) = &seen[0].command else {
        panic!("a throttled quote refuses the entry");
    };
    assert!(
        refusal.unquoted,
        "the quote was never read, so this is not a refusal on price"
    );
    assert_eq!(
        refusal.refutation.until_ms,
        Some(PAUSED_UNTIL),
        "the box is held until Dhan's pause ends, not until a leg ticks"
    );
    assert_eq!(
        *stage.measured.lock().expect("unpoisoned"),
        0,
        "a box refused at the quote costs no margin call"
    );
}

#[tokio::test]
async fn a_retry_behind_a_throttled_quote_rewinds_rather_than_going_out_unpriced() {
    let (inbound_send, inbound) = mpsc::channel(8);
    let (outbound, mut received) = mpsc::channel(8);
    let stage = Arc::new(Throttled::default());
    let quoting = Arc::clone(&stage);
    let forwarding = tokio::spawn(async move {
        forward(inbound, outbound, quoting.as_ref(), |_| {}).await;
    });

    inbound_send
        .send(Ticketed {
            ticket: 1,
            command: Command::Retry(Box::new(retry_waiting())),
        })
        .await
        .expect("the stage is listening");
    drop(inbound_send);

    let queued = received.recv().await.expect("the retry is forwarded");
    forwarding.await.expect("the stage finishes");
    assert_eq!(queued.command.label(), "rewind");
}

#[test]
fn a_throttled_quote_holds_the_box_for_the_pause_the_pacer_will_serve() {
    let before = crate::server::state::now_millis();
    let Quoted::Held { detail, until_ms } = Quoted::held("HTTP 429".to_owned()) else {
        panic!("a throttled quote is held, not merely unquoted");
    };
    let after = crate::server::state::now_millis();
    let pause = crate::dhan::pacing::pause().as_millis() as i64;

    assert_eq!(detail, "HTTP 429");
    assert!(
        until_ms >= before + pause && until_ms <= after + pause,
        "the hold must last as long as the pacer's pause: {until_ms} against {before}..{after} \
         plus {pause}"
    );
}
