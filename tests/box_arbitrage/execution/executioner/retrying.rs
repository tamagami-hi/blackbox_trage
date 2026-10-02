use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::orders::{
    EntryOrder, RetryBasis, RetryCheck, RetryLeg, RetryOrder,
};
use crate::box_arbitrage::execution::records::{BoxPhase, correlation};
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::execution::support::{ScriptedVenue, broker_says};
use crate::box_arbitrage::execution::venue::{Placed, Venue, VenueLeg};
use crate::common::money::{PRICE_UNITS_PER_RUPEE, Price};
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::reply::Status;

const SHORT_LEG: usize = 1;
const RUPEE: i64 = PRICE_UNITS_PER_RUPEE as i64;
const FIRST_BOX: &str = "2026-09-23-000001";

fn retrying(attempts: u32, depth_of: impl Fn(usize) -> Depth) -> EntryOrder {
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

fn bids_lower(depth: Depth, rupees: i64) -> Depth {
    depth.map(|mut level| {
        level.bid.price_units = level.bid.price_units.map(|units| units - rupees * RUPEE);
        level
    })
}

fn requote_of(
    intent: &Arc<str>,
    attempt: u32,
    (depth, limit_rupees): (Depth, i64),
    basis: RetryBasis,
) -> Command {
    let mut legs = [None; BOX_LEGS];
    legs[SHORT_LEG] = Some(RetryLeg {
        limit: Price::from_units(limit_rupees * RUPEE).expect("a price"),
        tick_units: 5_000,
        depth,
    });
    Command::Retry(Box::new(RetryOrder {
        intent: Arc::clone(intent),
        attempt,
        legs,
        check: unchecked(intent),
        basis,
    }))
}

pub(super) fn retry_of(intent: &Arc<str>, attempt: u32, depth: Depth) -> Command {
    requote_of(
        intent,
        attempt,
        (depth, 99),
        RetryBasis::GateHolds { net: Money::ZERO },
    )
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
            tick_units: 5_000,
            opened_at_ms: 0,
            rewinding: false,
            awaiting_retry: true,
            retries: 0,
            retry_paused_until_ms: None,
        },
        retry_percent: 0,
        floor_percent: 0,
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

pub(super) fn next_attempt(bench: &mut Bench) -> u32 {
    waiting(bench).retries + 1
}

fn aborted_because(bench: &Bench, intent: &str) -> Option<String> {
    bench
        .executioner
        .book
        .get(intent)
        .and_then(|held| held.detail.clone())
}

#[tokio::test]
async fn a_leg_that_could_not_fill_is_placed_again_at_once_then_waits_for_a_fresh_quote() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.retries, 2,
        "the executioner places the short leg again itself, with no watcher pass and no quote"
    );
    assert_eq!(stats.entries_aborted, 0);
    let held = bench
        .executioner
        .book
        .get(FIRST_BOX)
        .expect("the box is on the book");
    assert_eq!(held.legs[SHORT_LEG].retries, 2);
    assert_eq!(held.legs[SHORT_LEG].filled_units, 30);
    assert_eq!(
        held.legs[SHORT_LEG].correlation.as_deref(),
        Some(format!("{FIRST_BOX}-e{SHORT_LEG}r2").as_str())
    );
    assert!(
        waiting(&mut bench).awaiting_retry,
        "its two retries at the entry quote are spent, so it asks for a fresh quote"
    );
}

#[tokio::test]
async fn a_box_whose_retries_are_spent_waits_for_a_re_quote_and_completes_at_it() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;

    let box_waiting = waiting(&mut bench);
    assert!(
        box_waiting.awaiting_retry,
        "its one retry is spent, so it waits for a fresh Dhan quote"
    );
    assert_eq!(box_waiting.retries, 1);
    assert_eq!(box_waiting.filled_units[SHORT_LEG], 30);
    assert_eq!(bench.executioner.report().stats.entries_aborted, 0);

    bench
        .executioner
        .accept(retry_of(
            &box_waiting.intent,
            2,
            entry_book()[SHORT_LEG].depth,
        ))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.requotes, 1);
    assert_eq!(stats.retries, 2);
    assert_eq!(stats.entries_established, 1);
    let leg = &bench
        .executioner
        .book
        .get(&box_waiting.intent)
        .expect("the box is on the book")
        .legs[SHORT_LEG];
    assert_eq!(leg.filled_units, 100);
    assert_eq!(
        leg.correlation.as_deref(),
        Some(format!("{}-e{SHORT_LEG}r2", box_waiting.intent).as_str())
    );
    assert_eq!(
        leg.turnover,
        Money::from_rupees(30 * 100 + 60 * 100 + 10 * 99),
        "a fresh quote is today's book, so it is walked from its touch"
    );
}

#[tokio::test]
async fn after_every_cycle_the_box_asks_for_a_fresh_quote_and_tries_again_while_it_holds() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;
    let intent = waiting(&mut bench).intent;

    bench
        .executioner
        .accept(retry_of(&intent, 2, thin_book()[SHORT_LEG].depth))
        .await;

    let again = waiting(&mut bench);
    assert!(
        again.awaiting_retry,
        "the fresh quote's own try and its retry missed too, so it asks for the next quote"
    );
    assert_eq!(again.retries, 3);
    assert_eq!(bench.executioner.report().stats.entries_aborted, 0);

    bench
        .executioner
        .accept(retry_of(&intent, 4, entry_book()[SHORT_LEG].depth))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.requotes, 2);
    assert_eq!(stats.entries_established, 1);
}

#[tokio::test]
async fn with_no_retries_a_box_asks_for_its_re_quote_at_once() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(0))))
        .await;

    let box_waiting = waiting(&mut bench);
    assert!(box_waiting.awaiting_retry);
    assert_eq!(box_waiting.retries, 0);
    assert_eq!(bench.executioner.report().stats.retries, 0);
}

#[tokio::test]
async fn a_re_quote_for_an_attempt_already_past_is_ignored() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let intent = waiting(&mut bench).intent;
    let stale = next_attempt(&mut bench) + 1;
    let before = bench.executioner.journal.written();
    let retried = bench.executioner.report().stats.retries;

    bench
        .executioner
        .accept(retry_of(&intent, stale, entry_book()[SHORT_LEG].depth))
        .await;

    assert_eq!(bench.executioner.journal.written(), before);
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries_stale, 1);
    assert_eq!(stats.retries, retried);
    assert_eq!(stats.requotes, 0);
}

#[tokio::test]
async fn a_rewind_instead_of_a_re_quote_aborts_the_box() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(1))))
        .await;
    let intent = waiting(&mut bench).intent;

    bench
        .executioner
        .accept(Command::Rewind(Arc::clone(&intent), RewindReason::Unfilled))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_aborted, 1);
    assert_eq!(stats.requotes, 0);
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
}

async fn finished_at_a_lower_quote(basis: RetryBasis) -> (Bench, Arc<str>) {
    let mut bench = bench().await;
    let mut placed = thin_order(0);
    placed.budgets.entry_gate = placed.proposal.expected_net;
    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;
    let intent = waiting(&mut bench).intent;
    let lower = bids_lower(entry_book()[SHORT_LEG].depth, 10);

    bench
        .executioner
        .accept(requote_of(&intent, 1, (lower, 89), basis))
        .await;
    (bench, intent)
}

#[tokio::test]
async fn a_finishing_cycle_establishes_its_box_below_the_gate() {
    let (mut bench, intent) = finished_at_a_lower_quote(RetryBasis::Finishing {
        net: Money::from_rupees(1),
        unwinding: Money::ZERO,
    })
    .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.requotes_finishing, 1);
    assert_eq!(
        stats.entries_established, 1,
        "finishing was chosen over unwinding, so the box is kept though its fills miss the gate"
    );
    assert_eq!(
        bench.executioner.book.get(&intent).map(|held| held.state),
        Some(BoxState::Open)
    );
}

#[tokio::test]
async fn a_box_whose_fills_miss_the_gate_outside_a_finishing_cycle_is_still_missed() {
    let (mut bench, intent) =
        finished_at_a_lower_quote(RetryBasis::GateHolds { net: Money::ZERO }).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_established, 0);
    assert_eq!(
        stats.entries_missed, 1,
        "EVAL-10 still governs every other cycle"
    );
    assert_eq!(
        bench.executioner.book.get(&intent).map(|held| held.state),
        Some(BoxState::NeedsIntervention)
    );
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

const UPPER_PUT: usize = 2;

fn tag_of(leg: usize, attempt: u32) -> String {
    correlation(FIRST_BOX, BoxPhase::Entry, attempt, leg)
}

async fn traded(bench: &mut Bench, leg: &VenueLeg) {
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

fn placed_as(venue: &ScriptedVenue, tag: &str) -> VenueLeg {
    venue
        .placed()
        .into_iter()
        .find(|leg| leg.correlation == tag)
        .unwrap_or_else(|| panic!("{tag} was placed"))
}

#[tokio::test]
async fn a_rate_limited_buy_is_placed_again_at_the_entry_quotes_limit_once_dhans_second_passes() {
    let (mut bench, venue, placed) = live(1).await;
    venue.script(
        &tag_of(UPPER_PUT, 0),
        Placed::Rejected {
            broker_ref: None,
            code: Some("DH-904".to_owned()),
            detail: "Too many requests".to_owned(),
        },
    );

    let refused_at = std::time::Instant::now();
    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;
    assert_eq!(venue.placed().len(), 2, "both buys go together");
    assert!(
        venue.cancelled.lock().expect("unpoisoned").is_empty(),
        "a rate limit is retryable, so the legs already placed are not withdrawn"
    );

    let lower_call = placed_as(&venue, &tag_of(0, 0));
    traded(&mut bench, &lower_call).await;
    let cover = placed_as(&venue, &tag_of(SHORT_LEG, 0));
    assert_eq!(
        cover.side,
        crate::common::depth::Side::Sell,
        "the K1 call filled, so the K2 call sale that covers it goes while the K2 put waits"
    );
    assert_eq!(venue.placed().len(), 3);

    traded(&mut bench, &cover).await;
    let again = placed_as(&venue, &tag_of(UPPER_PUT, 1));
    assert!(
        refused_at.elapsed() >= std::time::Duration::from_millis(900),
        "Dhan refused a placement for its rate, so the next order waits out that second rather \
         than burning the retry inside it"
    );
    let entered = bench
        .executioner
        .book
        .get(FIRST_BOX)
        .expect("the box is on the book")
        .legs[UPPER_PUT]
        .intent;
    assert_eq!(
        again.limit_units, entered.limit_units,
        "the retry goes at the entry quote's limit, with no watcher pass and no new quote"
    );
    assert_eq!(
        venue.placed().len(),
        4,
        "the K1 put sale still waits for the K2 put"
    );

    traded(&mut bench, &again).await;
    let last = placed_as(&venue, &tag_of(3, 1));
    traded(&mut bench, &last).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.retries, 1);
    assert_eq!(stats.requotes, 0);
    assert_eq!(stats.entries_established, 1);
}

#[tokio::test]
async fn a_placement_that_failed_on_the_network_is_never_retried_blind() {
    let (mut bench, venue, placed) = live(3).await;
    let lost = tag_of(UPPER_PUT, 0);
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
        .get(FIRST_BOX)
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
    let lost = tag_of(UPPER_PUT, 0);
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
        .get(FIRST_BOX)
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

fn nearly_full_windows() -> crate::box_arbitrage::execution::throttle::OrderMeter {
    crate::box_arbitrage::execution::throttle::OrderMeter::with_recent(
        245,
        std::time::Instant::now() - std::time::Duration::from_secs(2),
    )
}

#[tokio::test]
async fn an_entry_waits_while_the_order_windows_cannot_fit_it() {
    let (mut bench, venue, placed) = live(2).await;
    bench.executioner.session.orders = nearly_full_windows();

    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.entries_refused_order_window, 1,
        "five orders are left in the minute and an entry may need eight"
    );
    assert_eq!(stats.entries_accepted, 0);
    assert!(venue.placed().is_empty());
}

#[tokio::test]
async fn a_new_cycle_is_rewound_when_the_windows_would_not_keep_every_boxs_closing_orders() {
    let (mut bench, venue, placed) = live(0).await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;
    let missed = placed_as(&venue, &tag_of(UPPER_PUT, 0));
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            &missed,
            Status::Expired,
            0,
            None,
        ))))
        .await;
    bench.executioner.session.orders = nearly_full_windows();
    let lower_call = placed_as(&venue, &tag_of(0, 0));
    traded(&mut bench, &lower_call).await;
    let cover = placed_as(&venue, &tag_of(SHORT_LEG, 0));
    traded(&mut bench, &cover).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.requotes, 0);
    assert_eq!(
        stats.entries_aborted, 1,
        "another cycle could need two orders, and this box's own close four, with four left"
    );
    assert_eq!(
        aborted_because(&bench, FIRST_BOX),
        Some(RewindReason::OrderWindow.detail())
    );
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
}
