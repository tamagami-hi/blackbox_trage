use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::records::Dispatched;
use crate::box_arbitrage::execution::synthetic::{entry_book, thin_book};
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::strategy::box_math::{expected_net_after_fill, signed_payoff};
use crate::common::money::{Money, format_rupees};
use crate::dhan::feed_packets::Depth;

const DAY: &str = "2026-09-23";

fn session() -> Session {
    Session {
        day: DAY.to_owned(),
        placer: crate::box_arbitrage::execution::venue::Placer::Paper,
        venue: None,
        sequence: 0,
        timings: Vec::new(),
        backend: Vec::new(),
        established: Vec::new(),
        orders: crate::box_arbitrage::execution::throttle::OrderMeter::default(),
        order_seconds: Vec::new(),
        endings: Vec::new(),
        paper: crate::box_arbitrage::execution::paper::PaperBooks::default(),
    }
}

async fn journal() -> (Journal, tempfile::TempDir) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution.jsonl");
    let (journal, _) = Journal::open(path).await.expect("a new journal");
    (journal, scratch)
}

fn with_depth(quotes: [Depth; BOX_LEGS]) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.proposal.legs = std::array::from_fn(|at| {
        let mut leg = placed.proposal.legs[at];
        leg.depth = quotes[at];
        leg
    });
    placed
}

#[test]
fn intent_identifiers_are_issued_in_order_and_never_repeat() {
    let mut session = session();
    let issued: Vec<String> = (0..3).map(|_| session.next_intent()).collect();
    assert_eq!(
        issued,
        vec![
            "2026-09-23-000001".to_owned(),
            "2026-09-23-000002".to_owned(),
            "2026-09-23-000003".to_owned(),
        ]
    );
}

#[tokio::test]
async fn a_book_that_fills_every_leg_establishes_the_box() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = order(&entry_book()).expect("the fixture prices");

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    assert_eq!(outcome, Some(EntryOutcome::Established));
    let held = book.get(&intent).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Open);
    assert_eq!(format_rupees(held.reserved), "45000.00");
    assert!(held.position.is_some());
    drop(scratch);
}

#[tokio::test]
async fn a_partial_fill_aborts_with_residual_and_keeps_the_margin() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let thin = thin_book();
    let placed = with_depth(std::array::from_fn(|at| thin[at].depth));

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    assert_eq!(
        outcome, None,
        "a short box is left to the retry rule rather than decided here"
    );
    let outcome = finish_entry(&mut journal, &mut book, &intent, &placed, false)
        .await
        .expect("the abort journals");
    assert_eq!(outcome, EntryOutcome::Aborted { residual: true });
    let held = book.get(&intent).expect("the box is on the book");
    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(format_rupees(held.reserved), "45000.00");
    assert_eq!(book.reservations().len(), 1);
    drop(scratch);
}

#[tokio::test]
async fn a_book_that_fills_nothing_aborts_flat_and_releases_the_margin() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = with_depth([Depth::default(); BOX_LEGS]);

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    assert_eq!(
        outcome, None,
        "a short box is left to the retry rule rather than decided here"
    );
    let outcome = finish_entry(&mut journal, &mut book, &intent, &placed, false)
        .await
        .expect("the abort journals");
    assert_eq!(outcome, EntryOutcome::Aborted { residual: false });
    let held = book.get(&intent).expect("the box is on the book");
    assert_eq!(
        held.state,
        BoxState::Aborted,
        "nothing filled, so the box is confirmed flat rather than needing intervention"
    );
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(book.reservations().len(), 0);
    assert_eq!(book.unresolved().count(), 0);
    drop(scratch);
}

#[tokio::test]
async fn the_entry_intent_is_journalled_before_any_leg_is_dispatched() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = order(&entry_book()).expect("the fixture prices");
    let (_, _) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    let bytes = tokio::fs::read(journal.path())
        .await
        .expect("the journal is readable");
    let outcome = crate::box_arbitrage::execution::journal::replay(&bytes).expect("it replays");
    assert!(matches!(
        outcome.records.first().map(|record| &record.event),
        Some(crate::box_arbitrage::execution::records::Event::EntryIntent(_))
    ));
    assert!(matches!(
        outcome.records.get(1).map(|record| &record.event),
        Some(crate::box_arbitrage::execution::records::Event::Dispatched(
            _
        ))
    ));
    drop(scratch);
}

#[tokio::test]
async fn a_correlation_id_the_broker_would_refuse_is_never_journalled() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let error = commit(
        &mut journal,
        &mut book,
        Event::Dispatched(Dispatched {
            intent: "2026-09-23-000001".to_owned(),
            phase: BoxPhase::Entry,
            leg: 0,
            correlation: "2026-09-23-000001/entry/leg-0".to_owned(),
        }),
    )
    .await
    .expect_err("an id holding a slash cannot be dispatched");

    assert!(
        format!("{error:#}").contains("letters, digits, space, underscore and hyphen"),
        "{error:#}"
    );
    assert_eq!(journal.written(), 0);
    assert_eq!(book.iter().count(), 0);
    drop(scratch);
}

#[tokio::test]
async fn a_record_the_reducer_refuses_never_reaches_the_journal() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = order(&entry_book()).expect("the fixture prices");
    enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");
    let before = journal.written();

    let refused = commit(
        &mut journal,
        &mut book,
        Event::Intervention(crate::box_arbitrage::execution::records::Intervention {
            intent: "never-opened".to_owned(),
            detail: "no such box".to_owned(),
            exit_charges_units: 0,
        }),
    )
    .await;

    assert!(refused.is_err());
    assert_eq!(journal.written(), before);
    let (_, replayed) = Journal::open(journal.path().to_path_buf())
        .await
        .expect("the journal reopens");
    Book::replay(&replayed.records)
        .expect("a refused record must not be durable, or the next restart refuses the day");
    drop(scratch);
}

#[tokio::test]
async fn an_establishment_states_the_edge_and_charges_its_fills_gave_not_the_proposal() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let improved: [Depth; BOX_LEGS] = std::array::from_fn(|at| {
        let mut depth = entry_book()[at].depth;
        for level in &mut depth {
            level.bid.price_units = level.bid.price_units.map(|price| price + 100_000);
            level.ask.price_units = level.ask.price_units.map(|price| price - 100_000);
        }
        depth
    });
    let placed = with_depth(improved);

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");
    assert_eq!(outcome, Some(EntryOutcome::Established));

    let held = book.get(&intent).expect("the box is on the book");
    let position = held.position.expect("established");
    let quantity = i128::from(placed.proposal.quantity.units());
    let improvement = Money::from_units(4 * 100_000 * quantity);
    assert_eq!(
        position.filled_debit,
        placed.proposal.debit.sub(improvement).expect("fits"),
        "every leg filled a rupee better than it was priced"
    );
    let gross = signed_payoff(
        placed.proposal.direction,
        placed.proposal.width_units,
        placed.proposal.quantity,
    )
    .and_then(|payoff| payoff.sub(position.filled_debit))
    .expect("fits");
    assert_eq!(
        position.gross_edge_at_entry, gross,
        "G_entry is the payoff less the filled debit, not the proposal's gross"
    );
    let charged = super::charges_of(
        &placed.card,
        held.legs.iter().map(|leg| (leg.intent.side, leg.turnover)),
    )
    .expect("the fills price");
    assert_eq!(position.entry_charges_incurred, charged);
    let exit_estimate = super::charges_of(
        &placed.card,
        held.legs
            .iter()
            .map(|leg| (leg.intent.side.reversed(), leg.turnover)),
    )
    .expect("the reversed fills price");
    assert_eq!(
        position.expected_net_at_entry,
        expected_net_after_fill(gross, charged, exit_estimate, &placed.budgets).expect("fits")
    );
    drop(scratch);
}

#[tokio::test]
async fn an_entry_sends_both_buys_before_either_sell_and_journals_no_gap() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = order(&entry_book()).expect("the fixture prices");
    let sides: [crate::common::depth::Side; BOX_LEGS] =
        std::array::from_fn(|at| placed.proposal.legs[at].side);

    enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");
    drop(journal);

    let (_, replayed) = Journal::open(scratch.path().join("execution.jsonl"))
        .await
        .expect("the journal reopens");
    let Event::EntryIntent(intent) = &replayed.records[0].event else {
        panic!("the entry intent is the first record");
    };
    assert!(
        intent.buy_first,
        "buys go first: the only order since ENT-10"
    );
    assert_eq!(intent.leg_gap_ms, 0);
    let order: Vec<crate::common::depth::Side> = replayed
        .records
        .iter()
        .filter_map(|record| match &record.event {
            Event::Dispatched(leg) => Some(sides[leg.leg]),
            _ => None,
        })
        .collect();
    use crate::common::depth::Side::{Buy, Sell};
    assert_eq!(
        order,
        vec![Buy, Buy, Sell, Sell],
        "both buys are sent before either sell"
    );
    drop(scratch);
}

async fn entered_against(gate: Money) -> (Book, String, Option<EntryOutcome>) {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.budgets.entry_gate = gate;
    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");
    drop(scratch);
    (book, intent, outcome)
}

#[tokio::test]
async fn a_box_whose_fills_miss_the_gate_is_missed_and_left_whole_for_the_unwind() {
    let (book, intent, _) = entered_against(Money::ZERO).await;
    let net = book
        .get(&intent)
        .and_then(|held| held.position)
        .expect("established against a zero gate")
        .expected_net_at_entry;

    let (_, _, at_the_gate) = entered_against(net).await;
    assert_eq!(
        at_the_gate,
        Some(EntryOutcome::Established),
        "a net equal to the gate meets it"
    );

    let above = net.add(Money::from_paise(1)).expect("fits");
    let (book, intent, outcome) = entered_against(above).await;
    assert_eq!(outcome, Some(EntryOutcome::Missed));
    let held = book.get(&intent).expect("the box stays on the book");
    assert_eq!(
        held.state,
        BoxState::NeedsIntervention,
        "every filled leg is a residual the watcher unwinds without asking, at limits on Dhan's quote"
    );
    assert!(
        held.legs
            .iter()
            .all(|leg| leg.filled_units == leg.intent.quantity_units),
        "nothing is cancelled: all four legs executed, so all four are unwound"
    );
    assert!(
        held.reserved > Money::ZERO,
        "the margin stays held until the unwind confirms the book flat"
    );
    assert!(
        held.detail
            .as_deref()
            .is_some_and(|detail| detail.starts_with("missed: the fills give an expected net")),
        "{:?}",
        held.detail
    );
}

#[tokio::test]
async fn two_paper_boxes_on_the_same_quoted_book_never_fill_from_the_same_units() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let mut session = session();
    let placed = order(&entry_book()).expect("the fixture prices");

    let (first, _) = enter(&mut journal, &mut book, &mut session, &placed)
        .await
        .expect("the first entry walks");
    let (second, _) = enter(&mut journal, &mut book, &mut session, &placed)
        .await
        .expect("the second entry walks");

    let filled = |intent: &str| {
        let held = book.get(intent).expect("on the book");
        std::array::from_fn::<u32, BOX_LEGS, _>(|at| held.legs[at].filled_units)
    };
    assert_eq!(filled(&first), [placed.proposal.quantity.units(); BOX_LEGS]);
    assert_eq!(
        filled(&second),
        [0; BOX_LEGS],
        "the first box took every unit these books showed (ENT-8)"
    );
    drop(scratch);
}
