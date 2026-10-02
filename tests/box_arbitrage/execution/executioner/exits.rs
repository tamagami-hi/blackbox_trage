use super::live::{fill_entry, live_bench, trade_all};
use super::*;
use crate::box_arbitrage::execution::records::{BoxPhase, Event};
use crate::box_arbitrage::execution::support::{ScriptedVenue, broker_says};
use crate::box_arbitrage::execution::venue::VenueLeg;
use crate::common::depth::Side;
use crate::dhan::orders::reply::Status;

fn journal_of(bench: &Bench) -> Vec<crate::box_arbitrage::execution::records::Record> {
    let bytes = std::fs::read(bench.executioner.journal.path()).expect("the journal was written");
    crate::box_arbitrage::execution::journal::replay(&bytes)
        .expect("it replays")
        .records
}

#[tokio::test]
async fn a_paper_exit_journals_both_buy_backs_filled_before_either_sell_goes() {
    let mut bench = bench().await;
    let entered = order(&entry_book()).expect("the fixture prices");
    bench
        .executioner
        .accept(Command::Enter(Box::new(entered)))
        .await;
    let held = bench.exposure.borrow_and_update().positions[0].clone();

    bench
        .executioner
        .accept(closing_order(&held.intent, &held.position))
        .await;
    assert_eq!(bench.executioner.report().stats.exits_settled, 1);

    let records = journal_of(&bench);
    let sides = records
        .iter()
        .find_map(|record| match &record.event {
            Event::ExitIntent(intent) => Some(intent.legs.map(|leg| leg.side)),
            _ => None,
        })
        .expect("the exit intent was journalled");
    let first_sell = records
        .iter()
        .position(|record| {
            matches!(&record.event, Event::Dispatched(sent)
                if sent.phase == BoxPhase::Exit && sides[sent.leg] == Side::Sell)
        })
        .expect("the sells went");
    let buy_back_fills: Vec<(usize, usize)> = records
        .iter()
        .enumerate()
        .filter_map(|(at, record)| match &record.event {
            Event::Fill(fill) if fill.phase == BoxPhase::Exit && sides[fill.leg] == Side::Buy => {
                Some((at, fill.leg))
            }
            _ => None,
        })
        .collect();
    let legs: std::collections::BTreeSet<usize> =
        buy_back_fills.iter().map(|(_, leg)| *leg).collect();
    assert_eq!(legs.len(), 2, "both buy-backs filled");
    assert!(
        buy_back_fills.iter().all(|(at, _)| *at < first_sell),
        "even with buy-first dispatch off, both buy-backs fill before a long leg is sold (EXT-6)"
    );
    drop(bench.scratch);
}

async fn opened_live() -> (Bench, Arc<ScriptedVenue>) {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    fill_entry(&mut bench, &venue).await;
    assert_eq!(bench.executioner.report().stats.entries_established, 1);
    bench.authority.send_replace(Authority {
        live_permitted: true,
        ..running()
    });
    (bench, venue)
}

async fn exit_with_one_buy_back_cancelled(bench: &mut Bench, venue: &ScriptedVenue) -> VenueLeg {
    let held = bench.exposure.borrow_and_update().positions[0].clone();
    bench
        .executioner
        .accept(closing_order(&held.intent, &held.position))
        .await;
    let buy_backs: Vec<VenueLeg> = venue.placed().into_iter().skip(BOX_LEGS).collect();
    assert_eq!(
        buy_backs.len(),
        2,
        "both buy-backs go together, one at each strike"
    );
    assert!(buy_backs.iter().all(|leg| leg.side == Side::Buy));

    trade_all(bench, &buy_backs[..1]).await;
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            &buy_backs[1],
            Status::Cancelled,
            0,
            None,
        ))))
        .await;
    let freed: Vec<VenueLeg> = venue.placed().into_iter().skip(BOX_LEGS + 2).collect();
    assert_eq!(
        freed.len(),
        1,
        "the long whose own short was bought back is sold; the other long still covers its short"
    );
    assert_eq!(freed[0].side, Side::Sell);
    freed[0].clone()
}

#[tokio::test]
async fn a_live_exit_whose_buy_back_does_not_fill_still_sells_the_other_types_long() {
    let (mut bench, venue) = opened_live().await;
    let freed = exit_with_one_buy_back_cancelled(&mut bench, &venue).await;
    trade_all(&mut bench, std::slice::from_ref(&freed)).await;

    assert_eq!(venue.placed().len(), BOX_LEGS + 3, "nothing else may go");
    let residual = bench.exposure.borrow_and_update().residual[0].clone();
    assert_eq!(
        residual
            .residual_units
            .iter()
            .filter(|units| **units > 0)
            .count(),
        2,
        "the short left open and the long that covers it remain: a vertical, unwound next"
    );
    drop(bench.scratch);
}

#[tokio::test]
async fn a_live_unwind_buys_a_short_back_before_it_sells_a_long() {
    let (mut bench, venue) = opened_live().await;
    let freed = exit_with_one_buy_back_cancelled(&mut bench, &venue).await;
    trade_all(&mut bench, std::slice::from_ref(&freed)).await;
    let residual = bench.exposure.borrow_and_update().residual[0].clone();
    let before = venue.placed().len();

    bench.executioner.accept(unwind_for(&residual)).await;

    let first: Vec<VenueLeg> = venue.placed().into_iter().skip(before).collect();
    assert_eq!(first.len(), 1, "only the buy-back goes first");
    assert_eq!(first[0].side, Side::Buy);
    trade_all(&mut bench, &first).await;
    let then: Vec<VenueLeg> = venue.placed().into_iter().skip(before + 1).collect();
    assert_eq!(then.len(), 1, "then the long it no longer has to cover");
    assert!(then.iter().all(|leg| leg.side == Side::Sell));
    drop(bench.scratch);
}

#[tokio::test]
async fn a_paper_unwind_buys_its_shorts_back_before_it_sells_and_ends_flat() {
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
    super::rewound_at_the_quote(&mut bench).await;
    let intent = Arc::clone(&bench.exposure.borrow_and_update().residual[0].intent);
    let residual = bench.exposure.borrow_and_update().residual[0].clone();
    assert!(
        residual
            .opened_sides
            .iter()
            .zip(residual.residual_units)
            .any(|(side, units)| *side == Side::Sell && units > 0),
        "the fixture strands a short leg, which the unwind must buy back"
    );

    bench.executioner.accept(unwind_for(&residual)).await;

    assert_eq!(
        bench.executioner.book.get(&intent).map(|held| held.state),
        Some(crate::box_arbitrage::execution::boxes::BoxState::Unwound),
        "once the buy-backs fill, the sells go and the box is flat"
    );
    let records = journal_of(&bench);
    let sides = records
        .iter()
        .find_map(|record| match &record.event {
            Event::UnwindIntent(unwound) => Some(unwound.legs.map(|leg| leg.side)),
            _ => None,
        })
        .expect("the unwind intent was journalled");
    let first_sell = records
        .iter()
        .position(|record| {
            matches!(&record.event, Event::Dispatched(sent)
                if sent.phase == BoxPhase::Unwind && sides[sent.leg] == Side::Sell)
        })
        .expect("the sells went");
    let last_buy_fill = records
        .iter()
        .rposition(|record| {
            matches!(&record.event, Event::Fill(fill)
                if fill.phase == BoxPhase::Unwind && sides[fill.leg] == Side::Buy)
        })
        .expect("the buy-backs filled");
    assert!(last_buy_fill < first_sell);
    drop(bench.scratch);
}
