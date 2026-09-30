use std::sync::Arc;

use tokio::sync::watch;

use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::executioner::{COMMAND_CAPACITY, ExecutionReport, run};
use crate::box_arbitrage::execution::legs::LegStatus;
use crate::box_arbitrage::execution::line::{CommandLine, Sent, UpdateLine};
use crate::box_arbitrage::execution::orders::{Command, Exposure};
use crate::box_arbitrage::execution::records::{Mode, correlation};
use crate::box_arbitrage::execution::support::{INTENT, QUANTITY, dispatched, entry};
use crate::control::Authority;
use crate::dhan::orders::reply::{Stated, Status};
use crate::dhan::orders::updates::Source;

const DAY: &str = "2026-09-23";

async fn dispatched_box(authority: Authority) -> (Executioner, tempfile::TempDir) {
    let (_, guard) = watch::channel(authority);
    dispatched_box_under(guard).await
}

async fn dispatched_box_under(
    guard: watch::Receiver<Authority>,
) -> (Executioner, tempfile::TempDir) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (published, _) = watch::channel(Arc::new(Exposure::default()));
    let (mut executioner, _) = Executioner::open(DAY, path, None, guard, published, Vec::new())
        .await
        .expect("the executioner opens");
    executioner
        .record(Event::EntryIntent(Box::new(entry(45_000))))
        .await
        .expect("the intent journals");
    for leg in 0..4 {
        executioner
            .record(dispatched(leg, BoxPhase::Entry))
            .await
            .expect("the leg dispatches");
    }
    (executioner, scratch)
}

fn running() -> Authority {
    Authority {
        killed: false,
        running: true,
        entries_open: true,
        live_permitted: false,
    }
}

fn update(
    leg: usize,
    source: Source,
    status: Status,
    filled: u32,
    average: Option<i64>,
) -> Command {
    Command::BrokerUpdate(Box::new(OrderUpdate {
        source,
        order_id: format!("11211118219{leg}"),
        correlation: Some(correlation(INTENT, BoxPhase::Entry, 0, leg)),
        stated: Stated::Known(status),
        quantity_units: Some(QUANTITY),
        filled_units: Some(filled),
        average_price_units: average,
        reason_code: None,
        reason: None,
    }))
}

fn leg(executioner: &Executioner, at: usize) -> LegRecord {
    executioner
        .book
        .get(INTENT)
        .expect("the box is on the book")
        .legs[at]
        .clone()
}

#[tokio::test]
async fn an_update_acknowledges_the_leg_it_names_and_journals_the_fill_it_implies() {
    let (mut executioner, _scratch) = dispatched_box(running()).await;

    executioner
        .accept(update(
            0,
            Source::Read,
            Status::PartTraded,
            60,
            Some(35_100_000),
        ))
        .await;
    executioner
        .accept(update(0, Source::Postback, Status::PartTraded, 60, None))
        .await;
    executioner
        .accept(update(
            0,
            Source::Read,
            Status::Traded,
            100,
            Some(35_112_000),
        ))
        .await;

    let filled = leg(&executioner, 0);
    assert_eq!(filled.broker_ref.as_deref(), Some("112111182190"));
    assert_eq!(filled.status(), LegStatus::Filled);
    assert_eq!(filled.filled_units, QUANTITY);
    assert_eq!(
        filled.turnover.units(),
        35_100_000 * 60 + 35_130_000 * 40,
        "the leg's money is the sum of the derived rises"
    );
    assert!(filled.fills.contains("112111182190:60"));
    assert!(filled.fills.contains("112111182190:100"));

    let stats = executioner.report().stats;
    assert_eq!(stats.broker_updates, 3);
    assert_eq!(stats.broker_updates_unmatched, 0);
    assert_eq!(stats.broker_conflicts, 0);
    assert_eq!(stats.failures, 0);
}

#[tokio::test]
async fn an_update_for_an_order_the_book_does_not_hold_changes_nothing() {
    let (mut executioner, _scratch) = dispatched_box(running()).await;
    let before = executioner.journal.written();

    executioner
        .accept(Command::BrokerUpdate(Box::new(OrderUpdate {
            source: Source::Postback,
            order_id: "999".to_owned(),
            correlation: Some("someone-elses-order".to_owned()),
            stated: Stated::Known(Status::Traded),
            quantity_units: Some(QUANTITY),
            filled_units: Some(QUANTITY),
            average_price_units: None,
            reason_code: None,
            reason: None,
        })))
        .await;

    assert_eq!(executioner.journal.written(), before);
    assert_eq!(executioner.report().stats.broker_updates_unmatched, 1);
}

#[tokio::test]
async fn a_rejection_and_a_cancellation_end_their_legs_with_the_broker_s_reason() {
    let (mut executioner, _scratch) = dispatched_box(running()).await;

    let Command::BrokerUpdate(mut rejected) =
        update(1, Source::Postback, Status::Rejected, 0, None)
    else {
        unreachable!()
    };
    rejected.reason_code = Some("16387".to_owned());
    rejected.reason = Some("RMS: margin exceeds".to_owned());
    executioner.accept(Command::BrokerUpdate(rejected)).await;
    executioner
        .accept(update(2, Source::Postback, Status::Cancelled, 0, None))
        .await;

    let refused = leg(&executioner, 1);
    assert_eq!(refused.status(), LegStatus::Rejected);
    assert_eq!(
        refused.rejection.as_deref(),
        Some("16387: RMS: margin exceeds")
    );
    assert_eq!(leg(&executioner, 2).status(), LegStatus::Cancelled);
    assert_eq!(
        executioner.book.get(INTENT).map(|held| held.state),
        Some(BoxState::Establishing),
        "ending legs does not decide the box"
    );
}

#[tokio::test]
async fn an_order_id_that_contradicts_the_acknowledged_one_is_flagged_and_not_applied() {
    let (mut executioner, _scratch) = dispatched_box(running()).await;
    executioner
        .accept(update(0, Source::Postback, Status::Pending, 0, None))
        .await;
    let before = executioner.journal.written();

    let Command::BrokerUpdate(mut other) =
        update(0, Source::Read, Status::Traded, QUANTITY, Some(35_100_000))
    else {
        unreachable!()
    };
    other.order_id = "555".to_owned();
    executioner.accept(Command::BrokerUpdate(other)).await;

    assert_eq!(executioner.journal.written(), before);
    let report = executioner.report();
    assert_eq!(report.stats.broker_conflicts, 1);
    assert!(report.faults.iter().any(|fault| fault.contains("555")));
    assert_eq!(leg(&executioner, 0).filled_units, 0);
}

#[tokio::test]
async fn a_broker_update_is_a_fact_and_is_recorded_even_when_the_engine_is_stopped() {
    let (mut executioner, _scratch) = dispatched_box(Authority {
        killed: true,
        running: false,
        entries_open: false,
        live_permitted: false,
    })
    .await;

    executioner
        .accept(update(
            3,
            Source::Read,
            Status::Traded,
            QUANTITY,
            Some(10_300_000),
        ))
        .await;

    assert_eq!(leg(&executioner, 3).status(), LegStatus::Filled);
    assert_eq!(executioner.report().stats.commands_refused_stopped, 0);
}

#[tokio::test]
async fn only_live_legs_still_working_count_as_orders_in_flight() {
    let (mut paper, _paper_scratch) = dispatched_box(running()).await;
    paper.publish();
    assert_eq!(
        paper.exposure.borrow().orders_in_flight,
        0,
        "a paper leg never reaches a broker, so it never opens the order stream"
    );

    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (published, watched) = watch::channel(Arc::new(Exposure::default()));
    let (_, guard) = watch::channel(running());
    let venue: Arc<dyn crate::box_arbitrage::execution::venue::Venue> =
        Arc::new(crate::box_arbitrage::execution::support::ScriptedVenue::default());
    let (mut live, _) = Executioner::open(DAY, path, Some(venue), guard, published, Vec::new())
        .await
        .expect("the executioner opens");
    let mut intent = entry(45_000);
    intent.mode = Mode::Live;
    live.record(Event::EntryIntent(Box::new(intent)))
        .await
        .expect("journals");
    for leg in 0..4 {
        live.record(dispatched(leg, BoxPhase::Entry))
            .await
            .expect("journals");
    }
    live.publish();
    assert_eq!(watched.borrow().orders_in_flight, 4);

    live.accept(update(
        0,
        Source::Read,
        Status::Traded,
        QUANTITY,
        Some(35_100_000),
    ))
    .await;
    live.accept(update(1, Source::Postback, Status::Rejected, 0, None))
        .await;
    assert_eq!(watched.borrow().orders_in_flight, 2);
    assert_eq!(watched.borrow().matched_updates, 2);
}

#[tokio::test]
async fn an_update_reaches_the_executioner_while_the_command_line_is_full() {
    let (switch, guard) = watch::channel(running());
    let (executioner, _scratch) = dispatched_box_under(guard).await;
    let engine = crate::server::state::EngineState::new();
    let (line, _stalled) = CommandLine::new(COMMAND_CAPACITY);
    let (updates, broker) = UpdateLine::new();
    engine.attach_execution(line.clone(), updates);
    let mut queued = 0;
    while let Sent::Queued(_) = line.send(Command::Verify(Arc::from(INTENT))) {
        queued += 1;
    }
    assert_eq!(
        queued, COMMAND_CAPACITY,
        "the pre-trade stage, waiting on its permits, has taken none of them"
    );

    let (_priced, priced) = tokio::sync::mpsc::channel(COMMAND_CAPACITY);
    let (reports, mut applied) = tokio::sync::mpsc::unbounded_channel();
    let serving = tokio::spawn(run(
        executioner,
        (priced, broker),
        move |report: ExecutionReport| {
            let _ = reports.send(report.stats.broker_updates);
        },
    ));
    let Command::BrokerUpdate(traded) = update(
        0,
        Source::Stream,
        Status::Traded,
        QUANTITY,
        Some(35_100_000),
    ) else {
        unreachable!("update builds a broker update");
    };

    engine
        .forward_update(*traded)
        .expect("an update never queues behind the pre-trade stage's 32 slots");

    let reached = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while let Some(applied_so_far) = applied.recv().await {
            if applied_so_far == 1 {
                return true;
            }
        }
        false
    })
    .await;
    assert_eq!(
        reached,
        Ok(true),
        "the update reached the executioner past a full command line"
    );
    serving.abort();
    drop(switch);
}

fn unwind_at_the_bid(residual: &crate::box_arbitrage::execution::orders::ResidualBox) -> Command {
    use crate::box_arbitrage::execution::orders::{UnwindLeg, UnwindOrder};
    use crate::box_arbitrage::execution::support::{depth_of, units};
    use crate::common::money::{Money, Price};

    let legs: [UnwindLeg; 4] = std::array::from_fn(|at| UnwindLeg {
        role: crate::box_arbitrage::strategy::box_math::Role::ORDER[at],
        side: residual.opened_sides[at].reversed(),
        security_id: residual.security_ids[at],
        quantity_units: residual.residual_units[at],
        limit: (residual.residual_units[at] > 0)
            .then(|| Price::from_units(units(330)).expect("a usable price")),
        reference_turnover: Money::ZERO,
        depth: depth_of(&[(330, 500)], &[(332, 500)]),
        tick_units: 5_000,
    });
    Command::Unwind(Box::new(UnwindOrder {
        intent: Arc::clone(&residual.intent),
        legs,
        reference_credit: Money::ZERO,
        card: crate::common::fees::DHAN_NSE_OPTIONS,
    }))
}

#[tokio::test]
async fn a_fill_after_a_flat_abort_is_unwound_at_once_and_a_replay_reproduces_the_book() {
    let (mut executioner, scratch) = dispatched_box(running()).await;
    for leg in 0..4 {
        executioner
            .record(Event::Cancelled(Cancelled {
                intent: INTENT.to_owned(),
                phase: BoxPhase::Entry,
                leg,
            }))
            .await
            .expect("the cancel journals");
    }
    executioner
        .record(Event::Aborted(
            crate::box_arbitrage::execution::records::Aborted {
                intent: INTENT.to_owned(),
                detail: "no leg filled at its limit".to_owned(),
                residual_units: [0; 4],
                charges_units: 0,
            },
        ))
        .await
        .expect("the flat abort journals");
    assert_eq!(
        executioner.book.get(INTENT).map(|held| held.state),
        Some(BoxState::Aborted)
    );

    executioner
        .accept(update(
            2,
            Source::Stream,
            Status::Traded,
            QUANTITY,
            Some(33_100_000),
        ))
        .await;

    let held = executioner
        .book
        .get(INTENT)
        .expect("the box is on the book");
    assert!(
        held.state.awaits_unwind() && held.state.holds_exposure(),
        "the late fill is a residual that holds exposure, never a box marked flat: {:?}",
        held.state
    );
    assert_eq!(held.residual_units(), [0, 0, QUANTITY, 0]);
    assert_eq!(
        held.reserved,
        crate::common::money::Money::from_units(entry(45_000).margin_units),
        "the residual holds the entry's margin again until it is unwound"
    );
    assert_eq!(
        executioner.report().stats.broker_conflicts,
        0,
        "a late fill is unwound, not left for the operator as a conflict"
    );
    let residual = executioner.exposure.borrow().residual.clone();
    assert_eq!(
        residual
            .iter()
            .map(|held| (held.intent.to_string(), held.residual_units))
            .collect::<Vec<_>>(),
        vec![(INTENT.to_owned(), [0, 0, QUANTITY, 0])],
        "the watcher unwinds every published residual on its next pass, all or none"
    );

    executioner.accept(unwind_at_the_bid(&residual[0])).await;

    let held = executioner
        .book
        .get(INTENT)
        .expect("the box is on the book");
    assert_eq!(held.state, BoxState::Unwound);
    assert_eq!(held.reserved, crate::common::money::Money::ZERO);
    assert_eq!(executioner.report().stats.unwinds_flattened, 1);

    let bytes = tokio::fs::read(scratch.path().join(format!("execution-{DAY}.jsonl")))
        .await
        .expect("the journal reads");
    let replayed =
        crate::box_arbitrage::execution::journal::replay(&bytes).expect("the journal decodes");
    let rebuilt = Book::replay(&replayed.records).expect("the journal reduces");
    assert!(
        rebuilt.matches(&executioner.book),
        "a replay reproduces the book, the late fill and its unwind included"
    );
}
