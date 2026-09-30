use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{ScriptedVenue, broker_says};
use crate::box_arbitrage::execution::venue::{Placed, Venue, VenueLeg};
use crate::dhan::orders::reply::Status;

pub(super) async fn live_bench() -> (Bench, Arc<ScriptedVenue>) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let venue = Arc::new(ScriptedVenue::default());
    let shared: Arc<dyn Venue> = venue.clone();
    let (bench, _) = bench_at(path, scratch, Placer::Live(shared)).await;
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    (bench, venue)
}

pub(super) async fn trade_all(bench: &mut Bench, legs: &[VenueLeg]) {
    for leg in legs {
        let update = broker_says(
            leg,
            Status::Traded,
            leg.quantity_units,
            Some(leg.limit_units),
        );
        bench
            .executioner
            .accept(Command::BrokerUpdate(Box::new(update)))
            .await;
    }
}

pub(super) async fn fill_entry(bench: &mut Bench, venue: &ScriptedVenue) {
    let buys = venue.placed();
    trade_all(bench, &buys).await;
    let sells: Vec<VenueLeg> = venue.placed().into_iter().skip(buys.len()).collect();
    trade_all(bench, &sells).await;
}

async fn close_hedged(bench: &mut Bench, venue: &ScriptedVenue, placed_before: usize) {
    let buy_backs: Vec<VenueLeg> = venue.placed().into_iter().skip(placed_before).collect();
    assert_eq!(
        buy_backs.len(),
        2,
        "hedge-first exits (EXT-6): the two buy-backs go first"
    );
    assert!(
        buy_backs
            .iter()
            .all(|leg| leg.side == crate::common::depth::Side::Buy)
    );
    trade_all(bench, &buy_backs).await;
    let sells: Vec<VenueLeg> = venue
        .placed()
        .into_iter()
        .skip(placed_before + buy_backs.len())
        .collect();
    assert_eq!(sells.len(), 2, "the sells follow once both buy-backs fill");
    assert!(
        sells
            .iter()
            .all(|leg| leg.side == crate::common::depth::Side::Sell)
    );
    trade_all(bench, &sells).await;
}

#[tokio::test]
async fn a_live_entry_places_every_leg_and_waits_for_the_broker_before_deciding() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;

    let buys = venue.placed();
    assert_eq!(buys.len(), 2, "hedge-first (ENT-2): the two buys go first");
    assert!(
        buys.iter()
            .all(|leg| leg.kind == crate::dhan::orders::request::Kind::Entry
                && leg.side == crate::common::depth::Side::Buy)
    );
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_accepted, 1);
    assert_eq!(
        stats.entries_established, 0,
        "an acknowledged order is not a fill; the box waits for the broker"
    );
    assert_eq!(bench.exposure.borrow_and_update().orders_in_flight, 2);

    trade_all(&mut bench, &buys[..1]).await;
    assert_eq!(
        venue.placed().len(),
        2,
        "no sell goes while a buy is unfilled, so no strike can hold a synthetic future"
    );
    trade_all(&mut bench, &buys[1..]).await;
    let sells: Vec<VenueLeg> = venue.placed().into_iter().skip(2).collect();
    assert_eq!(sells.len(), 2, "both sells go once both buys are filled");
    assert!(
        sells
            .iter()
            .all(|leg| leg.side == crate::common::depth::Side::Sell)
    );
    assert_eq!(bench.executioner.report().stats.entries_established, 0);

    trade_all(&mut bench, &sells).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_established, 1);
    assert_eq!(stats.open_boxes, 1);
    assert_eq!(bench.exposure.borrow_and_update().orders_in_flight, 0);
    drop(bench.scratch);
}

#[tokio::test]
async fn a_leg_the_broker_rejects_stops_the_dispatch_and_withdraws_what_was_placed() {
    let (mut bench, venue) = live_bench().await;
    let rejected = crate::box_arbitrage::execution::records::correlation(
        "2026-09-23-000001",
        BoxPhase::Entry,
        0,
        crate::box_arbitrage::execution::plan::dispatch_order(
            &crate::box_arbitrage::execution::support::long_legs(),
            true,
        )[1],
    );
    venue.script(
        &rejected,
        Placed::Rejected {
            broker_ref: None,
            code: Some("DH-906".to_owned()),
            detail: "errorMessage order rejected".to_owned(),
        },
    );
    let first = crate::box_arbitrage::execution::records::correlation(
        "2026-09-23-000001",
        BoxPhase::Entry,
        0,
        crate::box_arbitrage::execution::plan::dispatch_order(
            &crate::box_arbitrage::execution::support::long_legs(),
            true,
        )[0],
    );
    let mut cancelled_read = broker_says(
        &VenueLeg {
            correlation: first.clone(),
            kind: crate::dhan::orders::request::Kind::Entry,
            side: crate::common::depth::Side::Buy,
            security_id: 0,
            limit_units: 0,
            quantity_units: 100,
            order_type: crate::control::profiles::OrderType::Limit,
            validity: crate::control::profiles::Validity::Day,
            product: crate::control::profiles::ProductKind::Margin,
        },
        Status::Cancelled,
        0,
        None,
    );
    cancelled_read.source = crate::dhan::orders::updates::Source::Read;
    venue.answer_read(cancelled_read.clone());
    let order = crate::box_arbitrage::execution::plan::dispatch_order(
        &crate::box_arbitrage::execution::support::long_legs(),
        true,
    );
    let working: Vec<String> = [order[0], order[2], order[3]]
        .into_iter()
        .map(|leg| {
            crate::box_arbitrage::execution::records::correlation(
                "2026-09-23-000001",
                BoxPhase::Entry,
                0,
                leg,
            )
        })
        .collect();
    for tag in &working[1..] {
        let mut read = cancelled_read.clone();
        read.correlation = Some(tag.clone());
        read.order_id = crate::box_arbitrage::execution::support::broker_ref_of(tag);
        venue.answer_read(read);
    }

    bench.executioner.accept(entry(&entry_book())).await;

    assert_eq!(
        venue.placed().len(),
        2,
        "hedge-first: only the two buys went, and a refused buy means no sell ever goes"
    );
    let cancelled = venue.cancelled.lock().expect("unpoisoned").clone();
    assert_eq!(
        cancelled,
        vec![crate::box_arbitrage::execution::support::broker_ref_of(
            &working[0]
        )],
        "all or none: the refusal rewinds, and the buy still working is cancelled at once"
    );
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_aborted, 1);
    let refuted = bench.exposure.borrow_and_update().refuted.clone();
    assert_eq!(
        refuted.len(),
        1,
        "a box the exchange would not fill is held back until its unfilled legs' books move"
    );
    assert!(refuted[0].stale.iter().all(Option::is_some));
    let intent = bench
        .executioner
        .book
        .iter()
        .next()
        .expect("the box is on the book")
        .intent()
        .to_owned();
    assert_eq!(
        bench.executioner.book.get(&intent).map(|held| held.state),
        Some(BoxState::Aborted),
        "nothing filled, so the rewind leaves the book flat"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_kill_over_live_exposure_closes_the_book_before_it_halts() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    fill_entry(&mut bench, &venue).await;
    assert_eq!(bench.executioner.report().stats.entries_established, 1);

    bench.authority.send_replace(Authority {
        killed: true,
        live_permitted: true,
        ..running()
    });
    let intent = bench.exposure.borrow_and_update().positions[0]
        .intent
        .clone();
    let position = bench.exposure.borrow_and_update().positions[0].position;

    bench.executioner.accept(entry(&entry_book())).await;
    let refused = bench.executioner.report().stats;
    assert_eq!(
        refused.entries_refused_draining, 1,
        "no entry is accepted under any circumstance during a drain"
    );
    assert_eq!(refused.commands_refused_stopped, 0);

    bench
        .executioner
        .accept(closing_order(&intent, &position))
        .await;
    close_hedged(&mut bench, &venue, BOX_LEGS).await;
    let drained = bench.executioner.report().stats;
    assert_eq!(
        drained.exits_settled, 1,
        "the whole point of the drain is that the close still goes through"
    );
    assert_eq!(drained.open_boxes, 0);
    assert_eq!(
        drained.committed.map(format_rupees).as_deref(),
        Some("0.00"),
        "closing the book releases the margin it held"
    );

    bench.executioner.accept(entry(&entry_book())).await;
    let halted = bench.executioner.report().stats;
    assert_eq!(
        halted.commands_refused_stopped, 1,
        "flat means the kill becomes the immediate halt it already was"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn the_switch_alone_decides_each_entry_and_every_box_keeps_its_own_venue() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    assert_eq!(
        venue.placed().len(),
        2,
        "switch on: the entry places real orders, the buys first"
    );
    fill_entry(&mut bench, &venue).await;
    assert_eq!(bench.executioner.report().stats.entries_established, 1);
    let intent = bench.exposure.borrow_and_update().positions[0]
        .intent
        .clone();
    let position = bench.exposure.borrow_and_update().positions[0].position;

    bench.authority.send_replace(running());
    bench
        .executioner
        .accept(closing_order(&intent, &position))
        .await;
    close_hedged(&mut bench, &venue, BOX_LEGS).await;
    assert_eq!(
        venue.placed().len(),
        2 * BOX_LEGS,
        "switch off: a box opened live is still closed on the broker, never on paper"
    );
    let off = bench.executioner.report().stats;
    assert_eq!(off.exits_settled, 1);
    assert_eq!(
        off.mode,
        Mode::Paper,
        "with the switch off, new entries are paper"
    );

    bench.executioner.accept(entry(&entry_book())).await;
    let paper = bench.executioner.report().stats;
    assert_eq!(paper.entries_established, 2, "paper fills at once");
    assert_eq!(
        venue.placed().len(),
        2 * BOX_LEGS,
        "a paper entry never reaches Dhan"
    );
    drop(bench.scratch);
}

pub(super) fn read_of(
    leg: &VenueLeg,
    status: Status,
    filled: u32,
    average: Option<i64>,
) -> crate::dhan::orders::updates::OrderUpdate {
    let mut read = broker_says(leg, status, filled, average);
    read.source = crate::dhan::orders::updates::Source::Read;
    read
}

fn only_intent(bench: &Bench) -> Arc<str> {
    Arc::from(
        bench
            .executioner
            .book
            .iter()
            .next()
            .expect("the box is on the book")
            .intent(),
    )
}

#[tokio::test]
async fn a_status_read_applies_what_the_broker_says_of_every_working_leg() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let intent = only_intent(&bench);
    assert_eq!(
        bench.exposure.borrow_and_update().unconfirmed.len(),
        1,
        "a box with working legs is published for the watcher to price"
    );
    for _ in 0..2 {
        for leg in venue.placed() {
            venue.answer_read(read_of(
                &leg,
                Status::Traded,
                leg.quantity_units,
                Some(leg.limit_units),
            ));
        }
        bench
            .executioner
            .accept(Command::Verify(Arc::clone(&intent)))
            .await;
    }

    let stats = bench.executioner.report().stats;
    assert_eq!(
        venue.placed().len(),
        BOX_LEGS,
        "the first read found both buys filled, so the sells went, and the second read found them"
    );
    assert_eq!(stats.status_reads, 2);
    assert_eq!(stats.entries_established, 1);
    assert!(bench.exposure.borrow_and_update().unconfirmed.is_empty());
    drop(bench.scratch);
}

#[tokio::test]
async fn a_rewind_cancels_what_works_and_leaves_what_filled_for_the_unwind() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let intent = only_intent(&bench);
    let placed = venue.placed();
    let first = &placed[0];
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            first,
            Status::Traded,
            first.quantity_units,
            Some(first.limit_units),
        ))))
        .await;
    for leg in &placed[1..] {
        venue.answer_read(read_of(leg, Status::Cancelled, 0, None));
    }

    bench
        .executioner
        .accept(Command::Rewind(
            Arc::clone(&intent),
            crate::box_arbitrage::execution::rewind::RewindReason::Unfilled,
        ))
        .await;

    assert_eq!(
        venue.cancelled.lock().expect("unpoisoned").len(),
        1,
        "the other buy, still working, is cancelled; the filled one is not; no sell was sent"
    );
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.rewinds, 1);
    assert_eq!(stats.entries_aborted, 1);
    let held = bench
        .executioner
        .book
        .get(&intent)
        .expect("the box is on the book");
    assert_eq!(
        held.state,
        BoxState::NeedsIntervention,
        "the filled leg is reversed by the unwind, which the watcher sends without asking"
    );
    assert_eq!(bench.exposure.borrow_and_update().residual.len(), 1);
    drop(bench.scratch);
}

async fn rejected_then_read(read_reason: Option<&str>) -> (Bench, Arc<ScriptedVenue>) {
    let (mut bench, venue) = live_bench().await;
    let mut order = crate::box_arbitrage::execution::walkthrough::order(&entry_book())
        .expect("the fixture prices");
    order.execution.retry_attempts = Some(1);
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;
    let first = venue.placed()[0].clone();
    if let Some(reason) = read_reason {
        let mut read = read_of(&first, Status::Rejected, 0, None);
        read.reason = Some(reason.to_owned());
        venue.answer_read(read);
    }
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            &first,
            Status::Rejected,
            0,
            None,
        ))))
        .await;
    (bench, venue)
}

#[tokio::test]
async fn an_unexplained_rejection_is_read_back_and_the_broker_reason_decides() {
    let (mut bench, venue) =
        rejected_then_read(Some("Order price is outside the price band")).await;
    assert_eq!(
        bench.executioner.report().stats.status_reads,
        1,
        "the rejection named no reason, so the broker is asked before anything is decided"
    );
    assert!(
        venue.cancelled.lock().expect("unpoisoned").is_empty(),
        "a leg the broker says could not fill waits for its retry; nothing is withdrawn"
    );
    drop(bench.scratch);

    let (bench, venue) = rejected_then_read(Some("RMS: Margin Exceeds")).await;
    assert_eq!(
        venue.cancelled.lock().expect("unpoisoned").len(),
        1,
        "a refusal rewinds at once: the other working buy is cancelled, and no sell ever went"
    );
    drop(bench.scratch);

    let (mut bench, venue) = rejected_then_read(None).await;
    assert_eq!(bench.executioner.report().stats.status_reads, 1);
    assert_eq!(
        venue.cancelled.lock().expect("unpoisoned").len(),
        1,
        "a rejection nobody can explain is not retried: all or none rewinds"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn turning_live_on_publishes_live_before_any_command_so_the_socket_is_up_first() {
    let (mut bench, venue) = live_bench().await;
    bench.authority.send_replace(running());
    bench.executioner.follow_switch();
    assert_eq!(bench.exposure.borrow_and_update().mode, Mode::Paper);

    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    bench.executioner.follow_switch();
    assert_eq!(
        bench.exposure.borrow_and_update().mode,
        Mode::Live,
        "the order socket opens on this, so it must not wait for the first live entry"
    );
    assert!(
        venue.placed().is_empty(),
        "following the switch places nothing"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_fill_the_postback_cannot_price_is_read_back_from_dhan_at_once() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let first = venue.placed()[0].clone();
    venue.answer_read(read_of(
        &first,
        Status::Traded,
        first.quantity_units,
        Some(first.limit_units),
    ));

    let mut postback = broker_says(&first, Status::Traded, first.quantity_units, None);
    postback.source = crate::dhan::orders::updates::Source::Postback;
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(postback.clone())))
        .await;
    let mut late = broker_says(&first, Status::Pending, 0, None);
    late.source = crate::dhan::orders::updates::Source::Postback;
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(late)))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.status_reads, 1,
        "one read, prompted by the unpriced fill"
    );
    assert_eq!(
        stats.broker_conflicts, 0,
        "the late PENDING is stale, as Dhan delivered it on 2026-09-25"
    );
    let intent = only_intent(&bench);
    let leg = bench
        .executioner
        .book
        .get(intent.as_ref())
        .and_then(|held| {
            held.legs
                .iter()
                .find(|leg| leg.correlation.as_deref() == Some(first.correlation.as_str()))
                .cloned()
        })
        .expect("the leg is on the book");
    assert!(
        leg.is_filled(),
        "the read priced the fill the postback could not"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_restart_reads_back_a_live_unwind_and_finishes_it_flat() {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    for leg in &venue.placed() {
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
    let entry_legs = venue.placed();
    assert_eq!(
        entry_legs.len(),
        BOX_LEGS,
        "both buys filled, so both sells went"
    );
    venue.answer_read(read_of(&entry_legs[3], Status::Cancelled, 0, None));
    let mut refused = broker_says(&entry_legs[2], Status::Rejected, 0, None);
    refused.reason = Some("RMS: Margin Exceeds".to_owned());
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(refused)))
        .await;
    let residual = bench.exposure.borrow_and_update().residual[0].clone();
    bench.executioner.accept(unwind_for(&residual)).await;
    let unwind_legs: Vec<VenueLeg> = venue.placed().into_iter().skip(BOX_LEGS).collect();
    assert_eq!(
        unwind_legs.len(),
        2,
        "only the two filled buys are unwound: long options, never a synthetic future"
    );
    let intent = only_intent(&bench);
    assert_eq!(
        bench
            .executioner
            .book
            .get(intent.as_ref())
            .map(|held| held.state),
        Some(BoxState::Unwinding),
        "the process stops here, as algo_engine_2's did on 2026-09-25"
    );

    let path = bench.scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (published, _exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_authority, guard) = watch::channel(Authority {
        live_permitted: false,
        ..running()
    });
    let shared: Arc<dyn Venue> = venue.clone();
    let (mut restarted, _) =
        Executioner::open(DAY, path, Some(shared), guard, published, Vec::new())
            .await
            .expect("the journal reopens");
    for leg in &unwind_legs {
        venue.answer_read(read_of(
            leg,
            Status::Traded,
            leg.quantity_units,
            Some(leg.limit_units),
        ));
    }
    let unresolved = restarted
        .reconcile(Some(crate::common::fees::DHAN_NSE_OPTIONS))
        .await
        .expect("the reads apply");

    assert!(unresolved.is_empty(), "{unresolved:?}");
    let held = restarted
        .book
        .get(intent.as_ref())
        .expect("still on the book");
    assert_eq!(
        held.state,
        BoxState::Unwound,
        "Dhan's own book says both unwind legs traded, so the box finishes flat"
    );
    assert_eq!(held.residual_units(), [0; BOX_LEGS]);
    drop(bench.scratch);
}

#[derive(Debug, Default)]
struct SlowVenue {
    started: std::sync::Mutex<Vec<(crate::common::depth::Side, std::time::Instant)>>,
}

impl Venue for SlowVenue {
    fn place(&self, leg: VenueLeg) -> futures_util::future::BoxFuture<'_, Placed> {
        self.started
            .lock()
            .expect("unpoisoned")
            .push((leg.side, std::time::Instant::now()));
        Box::pin(async move {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            Placed::Accepted {
                broker_ref: crate::box_arbitrage::execution::support::broker_ref_of(
                    &leg.correlation,
                ),
            }
        })
    }

    fn cancel(
        &self,
        _broker_ref: String,
    ) -> futures_util::future::BoxFuture<'_, crate::dhan::orders::desk::Withdrawal> {
        Box::pin(async {
            crate::dhan::orders::desk::Withdrawal::Unknown("not exercised".to_owned())
        })
    }

    fn read(
        &self,
        _correlation: String,
    ) -> futures_util::future::BoxFuture<'_, Option<crate::dhan::orders::updates::OrderUpdate>>
    {
        Box::pin(async { None })
    }
}

#[tokio::test]
async fn both_buys_go_out_before_any_reply_and_no_sell_goes_until_they_fill() {
    use crate::common::depth::Side;

    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let venue = Arc::new(SlowVenue::default());
    let shared: Arc<dyn Venue> = venue.clone();
    let (mut bench, _) = bench_at(path, scratch, Placer::Live(shared)).await;
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    let order = crate::box_arbitrage::execution::walkthrough::order(&entry_book())
        .expect("the fixture prices");

    let began = std::time::Instant::now();
    bench
        .executioner
        .accept(Command::Enter(Box::new(order)))
        .await;
    let took = began.elapsed();

    let started = venue.started.lock().expect("unpoisoned").clone();
    assert_eq!(
        started.iter().map(|(side, _)| *side).collect::<Vec<_>>(),
        vec![Side::Buy, Side::Buy],
        "hedge-first (ENT-2): the buys go, and no sell goes before both are confirmed filled"
    );
    assert!(
        started[1].1.duration_since(started[0].1) < std::time::Duration::from_millis(150),
        "the second buy left before the first 200 ms reply"
    );
    assert!(
        took < std::time::Duration::from_millis(350),
        "two 200 ms replies waited one by one would take 400 ms; this took {took:?}"
    );
    drop(bench.scratch);
}
