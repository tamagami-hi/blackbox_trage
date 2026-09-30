use super::*;
use crate::box_arbitrage::execution::orders::Because;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::watcher::support::{box_ladder, snapshot_with};
use crate::common::depth::{Side, walk_resting};
use crate::dhan::depth_packets::DeepLevels;
use crate::dhan::feed_packets::DepthSide;

const RUPEE: i64 = crate::common::money::PRICE_UNITS_PER_RUPEE as i64;

fn rungs(from: i64, step: i64) -> DeepLevels {
    std::array::from_fn(|level| DepthSide {
        price_units: Some(from + step * level as i64),
        quantity: 60,
        orders: 1,
    })
}

fn quote_off(gate_rupees: i64) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.execution.quote_before_orders = false;
    placed.quoting.twenty_decided = true;
    placed.budgets.entry_gate = Money::from_rupees(gate_rupees);
    placed
}

fn holding(placed: &EntryOrder, legs: usize) -> EvaluationSnapshot {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    snapshot.deep = placed
        .proposal
        .legs
        .iter()
        .take(legs)
        .enumerate()
        .map(|(at, leg)| DeepQuote {
            at,
            security_id: leg.security_id,
            bids: rungs(leg.depth[0].bid.price_units.expect("a bid"), -RUPEE / 20),
            asks: rungs(leg.depth[0].ask.price_units.expect("an ask"), RUPEE / 20),
            live: true,
            revision: 1,
            age_us: Some(3_000),
        })
        .collect();
    snapshot
}

#[test]
fn only_an_entry_the_20_level_book_decided_skips_the_quote_and_only_with_the_switch_off() {
    let off = quote_off(0);
    assert!(skips_quote(&Command::Enter(Box::new(off.clone()))));

    let mut on = off.clone();
    on.execution.quote_before_orders = true;
    assert!(!skips_quote(&Command::Enter(Box::new(on))));

    let mut on_the_feed = off;
    on_the_feed.quoting.twenty_decided = false;
    assert!(
        !skips_quote(&Command::Enter(Box::new(on_the_feed))),
        "a box the 5-level feed decided is always quoted"
    );
}

#[test]
fn an_entry_without_the_quote_is_priced_and_limited_on_the_20_level_book() {
    let placed = quote_off(-1_000_000);
    let snapshot = holding(&placed, BOX_LEGS);

    let (sent, read) =
        confirm_on_twenty(placed.clone(), Some(&snapshot)).expect("four live books fill it");

    assert!(read.passed);
    assert_eq!(read.net, Some(sent.proposal.expected_net));
    assert_eq!(read.ages_us, [Some(3_000); BOX_LEGS]);
    for (at, leg) in sent.proposal.legs.iter().enumerate() {
        let book = &snapshot.deep[at];
        let resting = match leg.side {
            Side::Buy => &book.asks,
            Side::Sell => &book.bids,
        };
        let walked = walk_resting(resting, leg.side, sent.proposal.quantity).expect("it fills");
        assert_eq!(
            Some(leg.limit),
            walked.limit_price(sent.quoting.tick_size_units),
            "leg {at}"
        );
        assert_eq!(leg.reference_turnover, walked.turnover);
        assert_eq!(leg.depth[0].bid, book.bids[0]);
    }
    let sources = sources_on_twenty(
        (
            placed.proposal.legs.map(|leg| leg.reference_turnover),
            placed.proposal.expected_net,
        ),
        &read,
        &sent,
    );
    assert_eq!(sources.quote_net_units, None, "no quote was asked");
    assert!(
        sources
            .legs
            .iter()
            .all(|leg| leg.quote_turnover_units.is_none())
    );
}

#[test]
fn an_entry_without_the_quote_is_refused_on_a_missing_book_or_below_its_gate() {
    let placed = quote_off(-1_000_000);
    let three = holding(&placed, BOX_LEGS - 1);
    let refusal = confirm_on_twenty(placed.clone(), Some(&three)).expect_err("a leg is not live");
    assert_eq!(refusal.because, Because::Unquoted);
    assert!(confirm_on_twenty(placed, None).is_err());

    let dear = quote_off(1_000_000);
    let refusal = confirm_on_twenty(dear.clone(), Some(&holding(&dear, BOX_LEGS)))
        .expect_err("under the gate");
    assert_eq!(refusal.because, Because::Price);
    assert!(refusal.detail.contains("20-level"), "{}", refusal.detail);
}
