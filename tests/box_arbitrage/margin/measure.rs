use std::sync::Mutex;

use futures_util::future::BoxFuture;

use super::*;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::margin::table::BoxKey;
use crate::common::money::{Money, Price};

#[derive(Default)]
struct Counting {
    calls: Mutex<u32>,
    estimate: Option<(Money, i64)>,
    gaps: Mutex<Vec<i64>>,
}

impl Measure for Counting {
    fn measure<'call>(&'call self, _: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        *self.calls.lock().expect("unpoisoned") += 1;
        Box::pin(async { Exact::Measured(Money::from_rupees(900)) })
    }

    fn estimate(&self, _: &BoxKey) -> Option<(Money, i64)> {
        self.estimate
    }

    fn gapped(&self, basis_points: i64) {
        self.gaps.lock().expect("unpoisoned").push(basis_points);
    }
}

fn entry() -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.margin.headroom = Some(Money::from_rupees(1_000_000));
    placed
}

fn dearer_buy(mut placed: EntryOrder) -> EntryOrder {
    let buy = placed
        .proposal
        .legs
        .iter_mut()
        .find(|leg| leg.side == Side::Buy)
        .expect("a box buys two legs");
    buy.limit = Price::from_units(buy.limit.units() + 5_000).expect("a price");
    placed
}

async fn settled(staged: EntryOrder, stage: &Counting) -> EntryOrder {
    let early: Early = [(1, (entry(), Exact::Measured(Money::from_rupees(500))))].into();
    let forwarded = measured(
        vec![(1, Staged::Measuring(Box::new(staged)))],
        stage,
        &|_| {},
        &early,
    )
    .await;
    let [
        Ticketed {
            command: Command::Enter(order),
            ..
        },
    ] = forwarded.as_slice()
    else {
        panic!("the entry is forwarded: {forwarded:?}");
    };
    (**order).clone()
}

#[tokio::test]
async fn the_margin_measured_with_the_quote_stands_unless_dhans_buy_limits_raise_the_premium() {
    let alongside = Counting::default();
    let kept = settled(entry(), &alongside).await;
    assert_eq!(
        kept.margin.amount,
        Money::from_rupees(500),
        "the early figure"
    );
    assert_eq!(*alongside.calls.lock().expect("unpoisoned"), 0);

    let again = Counting::default();
    let remeasured = settled(dearer_buy(entry()), &again).await;
    assert_eq!(
        remeasured.margin.amount,
        Money::from_rupees(900),
        "measured again at the quoted buy limits"
    );
    assert_eq!(*again.calls.lock().expect("unpoisoned"), 1);

    let mut cheaper_sell = entry();
    let sell = cheaper_sell
        .proposal
        .legs
        .iter_mut()
        .find(|leg| leg.side == Side::Sell)
        .expect("a box sells two legs");
    sell.limit = Price::from_units(sell.limit.units() + 5_000).expect("a price");
    assert!(
        !raised(&entry(), &cheaper_sell),
        "only the buy legs' premium counts"
    );
}

#[tokio::test]
async fn every_exact_figure_carries_margin_senses_estimate_and_its_age_and_counts_the_gap() {
    let per_lot = Money::from_rupees(400);
    let stage = Counting {
        estimate: Some((per_lot, 1_790_000_000_000)),
        ..Counting::default()
    };

    let sent = settled(entry(), &stage).await;

    let estimate = sent
        .margin
        .estimate
        .expect("recorded beside the exact figure");
    assert_eq!(estimate.observed_at_ms, 1_790_000_000_000);
    assert_eq!(
        estimate.amount,
        crate::box_arbitrage::margin::table::required(per_lot, sent.execution.lot_multiplier, 100)
            .expect("fits")
    );
    let gaps = stage.gaps.lock().expect("unpoisoned").clone();
    assert_eq!(
        gaps,
        vec![gap_basis_points(Money::from_rupees(500), &estimate).expect("fits")]
    );
    assert_eq!(
        gap_basis_points(
            Money::from_rupees(1_200),
            &MarginEstimate {
                amount: Money::from_rupees(1_000),
                observed_at_ms: 0,
            }
        ),
        Some(2_000),
        "twenty percent over the estimate"
    );
}
