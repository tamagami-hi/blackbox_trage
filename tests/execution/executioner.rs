use super::*;
use crate::execution::orders::{Command, ExitOrder};
use crate::execution::synthetic::{
    MARGIN_RUPEES, closing_book, entry_book, exit_policy, identity, thin_book,
};
use crate::execution::walkthrough::order;
use crate::strategy::box_math::{BOX_LEGS, Forced, LegQuote, evaluate_exit, plan_exit};
use crate::strategy::fees::DHAN_NSE_OPTIONS;
use crate::strategy::money::{Money, format_rupees};

const DAY: &str = "2026-09-23";

fn running() -> Authority {
    Authority {
        killed: false,
        running: true,
        entries_open: true,
        live_permitted: false,
    }
}

struct Bench {
    executioner: Executioner,
    authority: watch::Sender<Authority>,
    committed: watch::Receiver<Arc<Reservations>>,
    exposure: watch::Receiver<Arc<Exposure>>,
    scratch: tempfile::TempDir,
}

async fn bench() -> Bench {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (bench, _) = bench_at(path.clone(), scratch, Mode::Paper).await;
    bench
}

async fn bench_at(
    path: std::path::PathBuf,
    scratch: tempfile::TempDir,
    mode: Mode,
) -> (Bench, Recovery) {
    let (reservations, committed) = watch::channel(Arc::new(Reservations::default()));
    let (published, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (authority, guard) = watch::channel(running());
    let (executioner, recovery) = Executioner::open(
        DAY,
        path.clone(),
        mode,
        guard,
        reservations,
        published,
        Vec::new(),
    )
    .await
    .expect("the executioner opens");
    (
        Bench {
            executioner,
            authority,
            committed,
            exposure,
            scratch,
        },
        recovery,
    )
}

fn entry(quotes: &[LegQuote; BOX_LEGS]) -> Command {
    Command::Enter(Box::new(order(quotes).expect("the fixture prices")))
}

fn closing_order(intent: &str, position: &crate::strategy::box_math::OpenBox) -> Command {
    let quotes = closing_book();
    let closing = plan_exit(position, &quotes, &DHAN_NSE_OPTIONS).expect("the closing walk prices");
    let economics =
        evaluate_exit(position, &closing, &exit_policy(), Forced::No).expect("the exit prices");
    Command::Exit(Box::new(ExitOrder {
        intent: Arc::from(intent),
        reason: economics.reason.expect("the fixture triggers an exit"),
        closing,
        security_ids: identity().security_ids,
        quotes: std::array::from_fn(|at| quotes[at].depth),
        closing_credit: economics.closing_credit,
        exit_charge_estimate: economics.exit_charge_estimate,
        net_pnl: economics.net_pnl,
        realisable_net: economics.realisable_net,
        card: DHAN_NSE_OPTIONS,
    }))
}

#[tokio::test]
async fn an_entry_establishes_a_box_and_publishes_its_margin_and_position() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_accepted, 1);
    assert_eq!(stats.entries_established, 1);
    assert_eq!(stats.entries_aborted, 0);
    assert_eq!(stats.open_boxes, 1);
    assert_eq!(stats.unresolved_boxes, 0);
    assert_eq!(
        stats.committed.map(format_rupees).as_deref(),
        Some("45000.00")
    );

    let committed = bench.committed.borrow_and_update().clone();
    assert_eq!(committed.len(), 1);
    assert_eq!(
        committed.committed_total(),
        Some(Money::from_rupees(MARGIN_RUPEES))
    );

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(exposure.positions.len(), 1);
    assert_eq!(exposure.live_keys.len(), 1);
    assert_eq!(
        exposure.positions[0].security_ids,
        identity().security_ids,
        "the published position must name contracts, not snapshot indices"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_second_entry_for_the_same_box_is_refused_rather_than_doubled() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    bench.executioner.accept(entry(&entry_book())).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_accepted, 1);
    assert_eq!(stats.entries_refused_duplicate, 1);
    assert_eq!(stats.open_boxes, 1);
    assert_eq!(
        stats.committed.map(format_rupees).as_deref(),
        Some("45000.00"),
        "a refused duplicate must not reserve a second time"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_thin_book_aborts_and_keeps_the_margin_it_reserved() {
    let mut bench = bench().await;
    let mut placed = order(&entry_book()).expect("the fixture prices");
    let thin = thin_book();
    placed.proposal.legs = std::array::from_fn(|at| {
        let mut leg = placed.proposal.legs[at];
        leg.depth = thin[at].depth;
        leg
    });
    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_established, 0);
    assert_eq!(stats.entries_aborted, 1);
    assert_eq!(stats.open_boxes, 0);
    assert_eq!(stats.unresolved_boxes, 1);
    assert_eq!(
        stats.committed.map(format_rupees).as_deref(),
        Some("45000.00")
    );

    let exposure = bench.exposure.borrow_and_update().clone();
    assert!(
        exposure.positions.is_empty(),
        "an unresolved box is not monitorable"
    );
    assert_eq!(
        exposure.live_keys.len(),
        1,
        "it still blocks a second attempt at the same box"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_full_loop_settles_and_releases_the_margin() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let exposure = bench.exposure.borrow_and_update().clone();
    let held = &exposure.positions[0];
    let established = bench.executioner.report();
    assert_eq!(established.open.len(), 1);
    assert_eq!(established.open[0].intent, held.intent.as_ref());

    bench
        .executioner
        .accept(closing_order(&held.intent, &held.position))
        .await;

    let report = bench.executioner.report();
    assert!(
        report.open.is_empty(),
        "a settled box must leave the published list, not only the count"
    );
    let stats = report.stats;
    assert_eq!(stats.exits_accepted, 1);
    assert_eq!(stats.exits_settled, 1);
    assert_eq!(stats.open_boxes, 0);
    assert_eq!(stats.unresolved_boxes, 0);
    assert_eq!(stats.committed, Some(Money::ZERO));
    assert_eq!(format_rupees(stats.realised.realised_gains), "1676.01");

    let committed = bench.committed.borrow_and_update().clone();
    assert_eq!(committed.len(), 0);
    let after = bench.exposure.borrow_and_update().clone();
    assert!(after.positions.is_empty());
    assert!(after.live_keys.is_empty());
    drop(bench.scratch);
}

#[tokio::test]
async fn an_exit_for_a_box_that_is_not_open_is_refused() {
    let mut bench = bench().await;
    let position = crate::strategy::box_math::OpenBox {
        direction: crate::strategy::box_math::Direction::Long,
        width_units: 50_000_000,
        quantity: crate::strategy::money::Quantity::from_units(100).expect("a usable quantity"),
        filled_debit: Money::from_rupees(47_760),
        gross_edge_at_entry: Money::from_rupees(2_240),
        expected_net_at_entry: Money::from_rupees(1_486),
        entry_charges_incurred: Money::from_rupees(153),
    };
    bench
        .executioner
        .accept(closing_order("2026-09-23-000099", &position))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.exits_accepted, 0);
    assert_eq!(stats.exits_refused_unknown, 1);
    assert_eq!(stats.failures, 0);
    drop(bench.scratch);
}

#[tokio::test]
async fn reopening_the_journal_recovers_the_margin_and_the_next_intent() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (mut first, fresh) = bench_at(path.clone(), scratch, Mode::Paper).await;
    assert_eq!(fresh.records, 0);
    first.executioner.accept(entry(&entry_book())).await;
    let written = first.executioner.report().stats.journal_records;
    assert!(written > 0);
    drop(first.executioner);

    let (second, recovery) = bench_at(path, first.scratch, Mode::Paper).await;
    assert_eq!(recovery.records as u64, written);
    assert_eq!(recovery.open.len(), 1);
    assert_eq!(
        recovery.committed.map(format_rupees).as_deref(),
        Some("45000.00")
    );
    assert_eq!(
        second.committed.borrow().committed_total(),
        Some(Money::from_rupees(MARGIN_RUPEES)),
        "the recovered table must be published before anything evaluates"
    );
    assert_eq!(second.exposure.borrow().positions.len(), 1);
    drop(second.scratch);
}

#[tokio::test]
async fn a_restart_does_not_reuse_an_intent_identifier() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (mut first, _) = bench_at(path.clone(), scratch, Mode::Paper).await;
    first.executioner.accept(entry(&entry_book())).await;
    let taken = first
        .exposure
        .borrow_and_update()
        .positions
        .first()
        .map(|held| held.intent.to_string())
        .expect("the first box is published");
    drop(first.executioner);

    let (mut second, _) = bench_at(path, first.scratch, Mode::Paper).await;
    let mut reused = order(&entry_book()).expect("the fixture prices");
    reused.proposal.identity.box_key = "ANOTHER|2026-10-29|1|2|long".to_owned();
    second
        .executioner
        .accept(Command::Enter(Box::new(reused)))
        .await;

    let issued: Vec<String> = second
        .exposure
        .borrow_and_update()
        .positions
        .iter()
        .map(|held| held.intent.to_string())
        .collect();
    assert_eq!(issued.len(), 2);
    assert!(
        issued.iter().filter(|intent| **intent == taken).count() == 1,
        "the identifier issued before the restart was handed out twice: {issued:?}"
    );
    drop(second.scratch);
}

#[tokio::test]
async fn a_journal_that_will_not_reduce_refuses_to_open() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let record = crate::execution::support::record(
        1,
        crate::execution::support::dispatched(0, crate::execution::records::BoxPhase::Entry),
    );
    tokio::fs::write(
        &path,
        crate::execution::journal::frame(&record).expect("the record encodes"),
    )
    .await
    .expect("the journal lands");

    let (reservations, _committed) = watch::channel(Arc::new(Reservations::default()));
    let (published, _exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_authority, guard) = watch::channel(Authority::default());
    let error = Executioner::open(
        DAY,
        path,
        Mode::Paper,
        guard,
        reservations,
        published,
        Vec::new(),
    )
    .await
    .expect_err("a dispatch without an intent cannot reduce");
    assert!(error.to_string().contains("will not reduce"));
    drop(scratch);
}

async fn stranded(bench: &mut Bench) -> Arc<str> {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    let thin = thin_book();
    placed.proposal.legs = std::array::from_fn(|at| {
        let mut leg = placed.proposal.legs[at];
        leg.depth = thin[at].depth;
        leg
    });
    bench
        .executioner
        .accept(Command::Enter(Box::new(placed)))
        .await;
    let exposure = bench.exposure.borrow_and_update().clone();
    Arc::clone(&exposure.residual[0].intent)
}

fn unwind_for(residual: &crate::execution::orders::ResidualBox) -> Command {
    let quotes = entry_book();
    let legs: [crate::execution::orders::UnwindLeg; BOX_LEGS] = std::array::from_fn(|at| {
        let side = residual.opened_sides[at].reversed();
        let units = residual.residual_units[at];
        let (limit, turnover) = match crate::strategy::money::Quantity::from_units(units) {
            Some(quantity) => {
                let summary = crate::strategy::depth::walk(&quotes[at].depth, side, quantity)
                    .expect("the residual walks");
                (
                    Some(
                        summary
                            .limit_price(quotes[at].terms.tick_size_units)
                            .expect("a tick-rounded limit"),
                    ),
                    summary.turnover,
                )
            }
            None => (None, Money::ZERO),
        };
        crate::execution::orders::UnwindLeg {
            role: crate::strategy::box_math::Role::ORDER[at],
            side,
            security_id: residual.security_ids[at],
            quantity_units: units,
            limit,
            reference_turnover: turnover,
            depth: quotes[at].depth,
        }
    });
    Command::Unwind(Box::new(crate::execution::orders::UnwindOrder {
        intent: Arc::clone(&residual.intent),
        legs,
        reference_credit: Money::ZERO,
        card: DHAN_NSE_OPTIONS,
    }))
}

#[tokio::test]
async fn a_residual_box_is_published_for_an_unwind_and_names_its_sides() {
    let mut bench = bench().await;
    let intent = stranded(&mut bench).await;

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(exposure.residual.len(), 1);
    let residual = &exposure.residual[0];
    assert_eq!(residual.intent, intent);
    assert_eq!(residual.residual_units, [100, 30, 100, 100]);
    assert!(!residual.requested);
    assert_eq!(
        residual.opened_sides,
        [
            crate::strategy::depth::Side::Buy,
            crate::strategy::depth::Side::Sell,
            crate::strategy::depth::Side::Buy,
            crate::strategy::depth::Side::Sell
        ],
        "the unwind has to know which way the legs were opened"
    );
    assert_eq!(bench.executioner.report().stats.awaiting_unwind, 1);
    drop(bench.scratch);
}

#[tokio::test]
async fn an_operator_request_marks_the_box_and_survives_until_it_is_flat() {
    let mut bench = bench().await;
    let intent = stranded(&mut bench).await;

    bench
        .executioner
        .accept(Command::RequestUnwind(Arc::clone(&intent)))
        .await;
    let marked = bench.exposure.borrow_and_update().clone();
    assert!(marked.residual[0].requested);
    assert_eq!(bench.executioner.report().stats.unwinds_requested, 1);

    let order = unwind_for(&marked.residual[0]);
    bench.executioner.accept(order).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.unwinds_accepted, 1);
    assert_eq!(stats.unwinds_flattened, 1);
    assert_eq!(stats.awaiting_unwind, 0);
    assert_eq!(stats.committed, Some(Money::ZERO));

    let after = bench.exposure.borrow_and_update().clone();
    assert!(after.residual.is_empty());
    assert!(
        after.live_keys.is_empty(),
        "a flattened box must release its key so the underlying can be traded again"
    );
    assert_eq!(bench.committed.borrow_and_update().len(), 0);
    drop(bench.scratch);
}

#[tokio::test]
async fn a_request_for_a_box_that_needs_nothing_is_refused() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let exposure = bench.exposure.borrow_and_update().clone();
    let open = Arc::clone(&exposure.positions[0].intent);

    bench.executioner.accept(Command::RequestUnwind(open)).await;
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.unwinds_requested, 0);
    assert_eq!(stats.unwinds_refused_unknown, 1);
    drop(bench.scratch);
}

#[tokio::test]
async fn the_flattened_box_replays_to_the_same_state() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (mut first, _) = bench_at(path.clone(), scratch, Mode::Paper).await;
    let _ = stranded(&mut first).await;
    let residual = first.exposure.borrow_and_update().clone();
    first
        .executioner
        .accept(unwind_for(&residual.residual[0]))
        .await;
    assert_eq!(first.executioner.report().stats.unwinds_flattened, 1);
    drop(first.executioner);

    let (second, recovery) = bench_at(path, first.scratch, Mode::Paper).await;
    assert!(recovery.unresolved.is_empty());
    assert_eq!(recovery.committed, Some(Money::ZERO));
    assert!(second.exposure.borrow().residual.is_empty());
    drop(second.scratch);
}

#[tokio::test]
async fn every_leg_stage_is_timed_before_any_adapter_could_place_an_order() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let report = bench.executioner.report();

    let stages: Vec<crate::metrics::latency::LegStage> =
        report.timings.iter().map(|(stage, _)| *stage).collect();
    for stage in [
        crate::metrics::latency::LegStage::Dispatch,
        crate::metrics::latency::LegStage::Acknowledged,
        crate::metrics::latency::LegStage::FirstFill,
        crate::metrics::latency::LegStage::FinalFill,
    ] {
        assert_eq!(
            stages.iter().filter(|seen| **seen == stage).count(),
            BOX_LEGS,
            "{} was not timed once per leg; this is the only round trip the system will ever \
             measure and it cannot be collected retroactively",
            stage.label()
        );
    }
    assert_eq!(
        report.backend.len(),
        1,
        "one command is one backend measurement"
    );
    assert!(
        report.timings.iter().all(|(_, micros)| *micros > 0),
        "a stage that reports zero microseconds is not measuring anything"
    );

    let drained = bench.executioner.report();
    assert!(
        drained.timings.is_empty() && drained.backend.is_empty(),
        "timings are drained on publication so a ring never counts a sample twice"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_kill_over_paper_exposure_refuses_every_command_at_the_intake() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let established = bench.executioner.report().stats;
    assert_eq!(established.entries_established, 1);
    let records_before = established.journal_records;

    bench.authority.send_replace(Authority {
        killed: true,
        ..running()
    });

    let intent = bench.exposure.borrow_and_update().positions[0]
        .intent
        .clone();
    let position = bench.exposure.borrow_and_update().positions[0].position;
    for command in [
        entry(&entry_book()),
        closing_order(&intent, &position),
        Command::RequestUnwind(intent.clone()),
    ] {
        bench.executioner.accept(command).await;
    }

    let stats = bench.executioner.report().stats;
    assert_eq!(
        stats.commands_refused_stopped, 3,
        "a paper box is fiction, so a kill over one halts immediately"
    );
    assert_eq!(stats.entries_accepted, 1, "no second entry was taken");
    assert_eq!(stats.exits_accepted, 0, "the exit never reached the book");
    assert_eq!(stats.unwinds_requested, 0);
    assert_eq!(
        stats.journal_records, records_before,
        "a refused command must write nothing to the journal"
    );
    assert_eq!(
        stats.committed.map(format_rupees).as_deref(),
        Some("45000.00"),
        "the open box keeps the margin it holds; a refusal does not settle"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_kill_over_live_exposure_closes_the_book_before_it_halts() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (mut bench, _) = bench_at(path, scratch, Mode::Live).await;
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    bench.executioner.accept(entry(&entry_book())).await;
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
async fn a_stopped_engine_still_lets_an_open_box_be_closed() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;

    bench.authority.send_replace(Authority {
        running: false,
        entries_open: false,
        ..running()
    });
    let intent = bench.exposure.borrow_and_update().positions[0]
        .intent
        .clone();
    let position = bench.exposure.borrow_and_update().positions[0].position;

    bench.executioner.accept(entry(&entry_book())).await;
    bench
        .executioner
        .accept(closing_order(&intent, &position))
        .await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.entries_refused_draining, 1);
    assert_eq!(
        stats.exits_settled, 1,
        "stopping means stop opening and keep closing"
    );
    assert_eq!(stats.commands_refused_stopped, 0);

    bench.executioner.accept(entry(&entry_book())).await;
    assert_eq!(
        bench.executioner.report().stats.commands_refused_stopped,
        1,
        "once flat there is nothing to drain, so the engine is stopped"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_live_entry_is_refused_until_live_trading_is_on() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (mut bench, _) = bench_at(path, scratch, Mode::Live).await;

    bench.executioner.accept(entry(&entry_book())).await;
    let refused = bench.executioner.report().stats;
    assert_eq!(refused.commands_refused_live_off, 1);
    assert_eq!(refused.entries_accepted, 0);
    assert_eq!(refused.journal_records, 0);

    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    bench.executioner.accept(entry(&entry_book())).await;

    let permitted = bench.executioner.report().stats;
    assert_eq!(permitted.commands_refused_live_off, 1);
    assert_eq!(permitted.entries_accepted, 1);
    assert_eq!(permitted.mode, Mode::Live);
    drop(bench.scratch);
}

#[tokio::test]
async fn a_box_open_at_the_close_is_still_held_the_next_day_and_can_be_closed() {
    const NEXT: &str = "2026-09-24";
    let mut day_one = bench().await;
    day_one.executioner.accept(entry(&entry_book())).await;
    let held_margin = day_one.executioner.report().stats.committed;
    let first = day_one
        .scratch
        .path()
        .join(format!("execution-{DAY}.jsonl"));
    let bytes = std::fs::read(&first).expect("the first journal reads");
    let replayed = crate::execution::journal::replay(&bytes).expect("it replays");
    let carried = crate::execution::carry::unfinished(&replayed.records).expect("it reduces");
    assert!(!carried.is_empty());

    let second = day_one
        .scratch
        .path()
        .join(format!("execution-{NEXT}.jsonl"));
    let (reservations, _committed) = watch::channel(Arc::new(Reservations::default()));
    let (published, mut exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_authority, guard) = watch::channel(running());
    let (mut day_two, recovery) = Executioner::open(
        NEXT,
        second.clone(),
        Mode::Paper,
        guard.clone(),
        reservations,
        published,
        carried.clone(),
    )
    .await
    .expect("the next day opens");
    assert_eq!(recovery.carried, 1);
    let report = day_two.report();
    assert_eq!(
        report.open.len(),
        1,
        "the carried box is on the new day's book"
    );
    assert!(report.open[0].intent.starts_with(DAY));
    assert_eq!(
        report.stats.committed, held_margin,
        "and it still holds its margin"
    );

    day_two.accept(entry(&entry_book())).await;
    assert_eq!(
        day_two.report().stats.entries_refused_duplicate,
        1,
        "a carried box still owns its key"
    );

    let held = exposure.borrow_and_update().positions[0].clone();
    day_two
        .accept(closing_order(&held.intent, &held.position))
        .await;
    assert_eq!(day_two.report().stats.exits_settled, 1);
    drop(day_two);
    let written = std::fs::read_to_string(&second)
        .expect("reads")
        .lines()
        .count();

    let (reservations, _committed) = watch::channel(Arc::new(Reservations::default()));
    let (published, _exposure) = watch::channel(Arc::new(Exposure::default()));
    let (mut restarted, _) = Executioner::open(
        NEXT,
        second.clone(),
        Mode::Paper,
        guard,
        reservations,
        published,
        carried,
    )
    .await
    .expect("the next day reopens");
    let replayed = restarted.report();
    assert!(
        replayed.open.is_empty(),
        "the close replays from the new day's journal"
    );
    assert_eq!(replayed.stats.committed, Some(Money::ZERO));
    assert_eq!(
        std::fs::read_to_string(&second)
            .expect("reads")
            .lines()
            .count(),
        written,
        "a restart copies nothing twice"
    );
    drop(day_one.scratch);
}

#[tokio::test]
async fn an_unwind_dispatches_only_the_legs_it_offsets() {
    let mut bench = bench().await;
    stranded(&mut bench).await;
    let mut partial = bench.exposure.borrow_and_update().residual[0].clone();
    partial.residual_units = [0, 30, 0, 0];

    bench.executioner.accept(unwind_for(&partial)).await;

    let bytes = tokio::fs::read(bench.executioner.journal.path())
        .await
        .expect("the journal is readable");
    let replayed = crate::execution::journal::replay(&bytes).expect("the journal replays");
    let dispatched: Vec<usize> = replayed
        .records
        .iter()
        .filter_map(|record| match &record.event {
            crate::execution::records::Event::Dispatched(event)
                if event.phase == crate::execution::records::BoxPhase::Unwind =>
            {
                Some(event.leg)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        dispatched,
        vec![1],
        "a leg with nothing to offset is not an order, and the wire refuses zero units"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn an_exit_that_fills_some_legs_offsets_them_and_prices_what_they_cost() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let held = bench.exposure.borrow_and_update().positions[0].clone();
    let Command::Exit(mut order) = closing_order(&held.intent, &held.position) else {
        panic!("the fixture builds an exit");
    };
    order.quotes[2] = crate::dhan_api::feed_packets::Depth::default();
    bench.executioner.accept(Command::Exit(order)).await;

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.exits_accepted, 1);
    assert_eq!(stats.exits_settled, 0);
    assert_eq!(stats.failures, 0);
    assert_eq!(stats.unresolved_boxes, 1);

    let quantity = held.position.quantity.units();
    let record = bench
        .executioner
        .book
        .get(&held.intent)
        .expect("the box is on the book");
    assert_eq!(
        record.state,
        crate::execution::boxes::BoxState::NeedsIntervention
    );
    assert_eq!(record.residual_units(), [0, 0, quantity, 0]);
    let closed = record.exit.as_ref().expect("the exit attempt is kept");
    let priced = crate::execution::driver::charges_of(
        &DHAN_NSE_OPTIONS,
        closed
            .legs
            .iter()
            .map(|leg| (leg.intent.side, leg.turnover)),
    )
    .expect("the filled legs price");
    assert!(priced > Money::ZERO);
    assert_eq!(record.unwind_charges, priced);

    let exposure = bench.exposure.borrow_and_update().clone();
    assert_eq!(exposure.residual.len(), 1);
    assert_eq!(exposure.residual[0].residual_units, [0, 0, quantity, 0]);
    drop(bench.scratch);
}
