use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::orders::{EntryOrder, RetryCheck, RetryLeg, RetryOrder};
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{ScriptedVenue, broker_says};
use crate::box_arbitrage::execution::venue::{Placed, Venue};
use crate::common::money::Price;
use crate::dhan::orders::reply::Status;

const SHORT_LEG: usize = 1;

fn retrying(
    attempts: u32,
    depth_of: impl Fn(usize) -> crate::dhan::feed_packets::Depth,
) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.execution.retry_attempts = Some(attempts);
    placed.proposal.legs = std::array::from_fn(|at| {
        let mut leg = placed.proposal.legs[at];
        leg.depth = depth_of(at);
        leg
    });
    placed
}

pub(super) fn thin_order(attempts: u32) -> EntryOrder {
    let thin = thin_book();
    retrying(attempts, |at| thin[at].depth)
}

pub(super) fn retry_of(
    intent: &Arc<str>,
    attempt: u32,
    depth: crate::dhan::feed_packets::Depth,
) -> Command {
    let mut legs = [None; BOX_LEGS];
    legs[SHORT_LEG] = Some(RetryLeg {
        limit: Price::from_units(99 * 100_000).expect("a price"),
        tick_units: 5_000,
        depth,
    });
    Command::Retry(Box::new(RetryOrder {
        intent: Arc::clone(intent),
        attempt,
        legs,
        check: unchecked(intent),
    }))
}

fn unchecked(intent: &Arc<str>) -> RetryCheck {
    RetryCheck {
        held: crate::box_arbitrage::execution::share::UnconfirmedBox {
            intent: Arc::clone(intent),
            security_ids: [0; BOX_LEGS],
            sides: [crate::common::depth::Side::Buy; BOX_LEGS],
            quantity_units: 0,
            filled_units: [0; BOX_LEGS],
            turnover: [Money::ZERO; BOX_LEGS],
            reference_turnover: [Money::ZERO; BOX_LEGS],
            expected_net: Money::ZERO,
            entry_gate: Money::ZERO,
            card: crate::common::fees::DHAN_NSE_OPTIONS,
            rewinding: false,
            awaiting_retry: true,
            retries: 0,
            retry_paused_until_ms: None,
        },
        retry_percent: 0,
    }
}

pub(super) fn waiting(bench: &mut Bench) -> crate::box_arbitrage::execution::share::UnconfirmedBox {
    bench
        .exposure
        .borrow_and_update()
        .unconfirmed
        .first()
        .cloned()
        .expect("the short box is published")
}

#[tokio::test]
async fn a_paper_leg_the_book_could_not_fill_waits_for_the_retry_rule_and_fills_on_the_retry() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.entries_aborted, 0,
        "a retryable short leg is not an abort yet"
    );
    assert_eq!(stats.entries_established, 0);
    let box_waiting = waiting(&mut bench);
    assert!(box_waiting.awaiting_retry);
    assert_eq!(box_waiting.retries, 0);
    assert_eq!(box_waiting.filled_units[SHORT_LEG], 30);

    bench
        .executioner
        .accept(retry_of(
            &box_waiting.intent,
            1,
            entry_book()[SHORT_LEG].depth,
        ))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries, 1);
    assert_eq!(stats.entries_established, 1);
    let held = bench
        .executioner
        .book
        .get(&box_waiting.intent)
        .expect("the box is on the book");
    let leg = &held.legs[SHORT_LEG];
    assert_eq!(leg.filled_units, 100);
    assert_eq!(leg.retries, 1);
    assert_eq!(
        leg.correlation.as_deref(),
        Some(format!("{}-e{SHORT_LEG}r1", box_waiting.intent).as_str()),
        "the retry is a new order with its own correlation id"
    );
    assert_eq!(
        leg.turnover,
        Money::from_rupees(30 * 100 + 30 * 100 + 40 * 99),
        "the first 30 at the touch were already taken, so the retry walks past them"
    );
}

#[tokio::test]
async fn a_box_whose_retries_are_spent_is_rewound() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;
    let intent = waiting(&mut bench).intent;

    bench
        .executioner
        .accept(retry_of(&intent, 1, thin_book()[SHORT_LEG].depth))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries, 1);
    assert_eq!(
        stats.entries_aborted, 1,
        "one attempt was allowed and it came up short"
    );
    assert_eq!(
        bench.executioner.book.get(&intent).map(|held| held.state),
        Some(BoxState::NeedsIntervention)
    );
}

#[tokio::test]
async fn no_retry_is_attempted_when_the_profile_allows_none() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(0))))
        .await;
    assert_eq!(bench.executioner.report().stats.entries_aborted, 1);
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
}

#[tokio::test]
async fn a_retry_for_an_attempt_already_past_is_ignored() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let before = bench.executioner.journal.written();

    bench
        .executioner
        .accept(retry_of(&intent, 2, entry_book()[SHORT_LEG].depth))
        .await;

    assert_eq!(bench.executioner.journal.written(), before);
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries_stale, 1);
    assert_eq!(stats.retries, 0);
}

#[tokio::test]
async fn a_rewind_instead_of_a_retry_aborts_the_box() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;
    let intent = waiting(&mut bench).intent;

    bench
        .executioner
        .accept(Command::Rewind(
            Arc::clone(&intent),
            crate::box_arbitrage::execution::rewind::RewindReason::Unfilled,
        ))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_aborted, 1);
    assert_eq!(stats.retries, 0);
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
}

async fn live(attempts: u32) -> (Bench, Arc<ScriptedVenue>, EntryOrder) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let venue = Arc::new(ScriptedVenue::default());
    let shared: Arc<dyn Venue> = venue.clone();
    let (bench, _) = bench_at(path, scratch, Placer::Live(shared)).await;
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    (
        bench,
        venue,
        retrying(attempts, |at| entry_book()[at].depth),
    )
}

fn second_in_line() -> (usize, String) {
    let order = crate::box_arbitrage::execution::plan::dispatch_order(
        &crate::box_arbitrage::execution::support::long_legs(),
        true,
    );
    let leg = order[1];
    (
        leg,
        crate::box_arbitrage::execution::records::correlation(
            "2026-09-23-000001",
            BoxPhase::Entry,
            0,
            leg,
        ),
    )
}

#[tokio::test]
async fn a_rate_limited_leg_keeps_what_was_placed_and_is_placed_again_on_the_retry() {
    let (mut bench, venue, placed) = live(1).await;
    let (refused_leg, refused) = second_in_line();
    venue.script(
        &refused,
        Placed::Rejected {
            broker_ref: None,
            code: Some("DH-904".to_owned()),
            detail: "Too many requests".to_owned(),
        },
    );

    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;
    assert_eq!(
        venue.placed().len(),
        2,
        "both buys go out before any reply comes back; the sells wait for them (ENT-2)"
    );
    assert!(
        venue.cancelled.lock().expect("unpoisoned").is_empty(),
        "a rate limit is retryable, so the legs already placed are not withdrawn"
    );
    for leg in venue
        .placed()
        .into_iter()
        .filter(|leg| leg.correlation != refused)
    {
        bench
            .executioner
            .accept(Command::BrokerUpdate(Box::new(broker_says(
                &leg,
                Status::Traded,
                leg.quantity_units,
                Some(leg.limit_units),
            ))))
            .await;
    }

    let box_waiting = waiting(&mut bench);
    assert!(box_waiting.awaiting_retry);
    let mut legs = [None; BOX_LEGS];
    for (at, slot) in legs.iter_mut().enumerate() {
        if box_waiting.filled_units[at] < box_waiting.quantity_units {
            *slot = Some(RetryLeg {
                limit: Price::from_units(
                    entry_book()[at].depth[1]
                        .ask
                        .price_units
                        .expect("a price")
                        .max(entry_book()[at].depth[1].bid.price_units.expect("a price")),
                )
                .expect("a price"),
                tick_units: 5_000,
                depth: entry_book()[at].depth,
            });
        }
    }
    bench
        .executioner
        .accept(Command::Retry(Box::new(RetryOrder {
            intent: Arc::clone(&box_waiting.intent),
            attempt: 1,
            legs,
            check: unchecked(&box_waiting.intent),
        })))
        .await;

    let retried: Vec<_> = venue.placed().into_iter().skip(2).collect();
    assert_eq!(
        retried.len(),
        1,
        "only the buy still unfilled is placed; no sell goes before it fills"
    );
    assert!(
        retried
            .iter()
            .any(|leg| leg.correlation.ends_with(&format!("-e{refused_leg}r1")))
    );
    for leg in &retried {
        bench
            .executioner
            .accept(Command::BrokerUpdate(Box::new(broker_says(
                leg,
                Status::Traded,
                leg.quantity_units,
                Some(leg.limit_units),
            ))))
            .await;
    }
    let sells: Vec<_> = venue.placed().into_iter().skip(3).collect();
    assert_eq!(
        sells.len(),
        2,
        "with both buys filled, both sells go in the same round"
    );
    assert!(
        sells
            .iter()
            .all(|leg| leg.side == crate::common::depth::Side::Sell
                && leg.correlation.ends_with("r1"))
    );
    for leg in &sells {
        bench
            .executioner
            .accept(Command::BrokerUpdate(Box::new(broker_says(
                leg,
                Status::Traded,
                leg.quantity_units,
                Some(leg.limit_units),
            ))))
            .await;
    }
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries, 1);
    assert_eq!(stats.entries_established, 1);
}

#[tokio::test]
async fn a_placement_that_failed_on_the_network_is_never_retried_blind() {
    let (mut bench, venue, placed) = live(3).await;
    let (_, lost) = second_in_line();
    venue.script(
        &lost,
        Placed::Unknown("the call did not complete".to_owned()),
    );

    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;

    let held = bench
        .executioner
        .book
        .iter()
        .next()
        .expect("the box is on the book")
        .clone();
    let unknown = held
        .legs
        .iter()
        .find(|leg| leg.correlation.as_deref() == Some(lost.as_str()))
        .expect("the lost leg was dispatched");
    assert!(
        unknown.working(),
        "the order may exist, so the leg stays working until the broker names it"
    );
    let box_waiting = waiting(&mut bench);
    assert!(
        !box_waiting.awaiting_retry,
        "nothing is retried while a leg's fate is unknown"
    );
    assert_eq!(bench.executioner.report().stats.retries, 0);
}

#[tokio::test]
async fn a_network_code_on_placement_is_read_first_rather_than_taken_as_a_rejection() {
    let (mut bench, venue, placed) = live(3).await;
    let (_, lost) = second_in_line();
    venue.script(
        &lost,
        Placed::Rejected {
            broker_ref: None,
            code: Some("DH-909".to_owned()),
            detail: "network error".to_owned(),
        },
    );

    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;

    let held = bench
        .executioner
        .book
        .iter()
        .next()
        .expect("the box is on the book")
        .clone();
    let leg = held
        .legs
        .iter()
        .find(|leg| leg.correlation.as_deref() == Some(lost.as_str()))
        .expect("the leg was dispatched");
    assert_eq!(
        leg.rejection, None,
        "DH-909 does not say the order was refused"
    );
    assert!(leg.working());
}
