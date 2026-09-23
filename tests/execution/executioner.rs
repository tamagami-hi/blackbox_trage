use super::*;
use crate::execution::orders::{Command, ExitOrder};
use crate::execution::synthetic::{
    MARGIN_RUPEES, closing_book, entry_book, exit_policy, identity, thin_book,
};
use crate::execution::walkthrough::order;
use crate::strategy::box_math::{BOX_LEGS, LegQuote, evaluate_exit, plan_exit};
use crate::strategy::fees::DHAN_NSE_OPTIONS;
use crate::strategy::money::{Money, format_rupees};

const DAY: &str = "2026-09-23";

struct Bench {
    executioner: Executioner,
    committed: watch::Receiver<Arc<Reservations>>,
    exposure: watch::Receiver<Arc<Exposure>>,
    scratch: tempfile::TempDir,
}

async fn bench() -> Bench {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (bench, _) = bench_at(path.clone(), scratch).await;
    bench
}

async fn bench_at(path: std::path::PathBuf, scratch: tempfile::TempDir) -> (Bench, Recovery) {
    let (reservations, committed) = watch::channel(Arc::new(Reservations::default()));
    let (published, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (executioner, recovery) =
        Executioner::open(DAY, path.clone(), Mode::Paper, reservations, published)
            .await
            .expect("the executioner opens");
    (
        Bench {
            executioner,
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
        evaluate_exit(position, &closing, &exit_policy(), false).expect("the exit prices");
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
    }))
}

#[tokio::test]
async fn an_entry_establishes_a_box_and_publishes_its_margin_and_position() {
    let mut bench = bench().await;
    bench.executioner.accept(entry(&entry_book())).await;

    let stats = bench.executioner.stats();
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

    let stats = bench.executioner.stats();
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

    let stats = bench.executioner.stats();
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

    bench
        .executioner
        .accept(closing_order(&held.intent, &held.position))
        .await;

    let stats = bench.executioner.stats();
    assert_eq!(stats.exits_accepted, 1);
    assert_eq!(stats.exits_settled, 1);
    assert_eq!(stats.open_boxes, 0);
    assert_eq!(stats.unresolved_boxes, 0);
    assert_eq!(stats.committed, Some(Money::ZERO));
    assert_eq!(format_rupees(stats.realised.realised_gains), "1723.01");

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

    let stats = bench.executioner.stats();
    assert_eq!(stats.exits_accepted, 0);
    assert_eq!(stats.exits_refused_unknown, 1);
    assert_eq!(stats.failures, 0);
    drop(bench.scratch);
}

#[tokio::test]
async fn reopening_the_journal_recovers_the_margin_and_the_next_intent() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let (mut first, fresh) = bench_at(path.clone(), scratch).await;
    assert_eq!(fresh.records, 0);
    first.executioner.accept(entry(&entry_book())).await;
    let written = first.executioner.stats().journal_records;
    assert!(written > 0);
    drop(first.executioner);

    let (second, recovery) = bench_at(path, first.scratch).await;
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
    let (mut first, _) = bench_at(path.clone(), scratch).await;
    first.executioner.accept(entry(&entry_book())).await;
    let taken = first
        .exposure
        .borrow_and_update()
        .positions
        .first()
        .map(|held| held.intent.to_string())
        .expect("the first box is published");
    drop(first.executioner);

    let (mut second, _) = bench_at(path, first.scratch).await;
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
    let error = Executioner::open(DAY, path, Mode::Paper, reservations, published)
        .await
        .expect_err("a dispatch without an intent cannot reduce");
    assert!(error.to_string().contains("will not reduce"));
    drop(scratch);
}
