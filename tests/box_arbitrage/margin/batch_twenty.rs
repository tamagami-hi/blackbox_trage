use super::*;
use crate::box_arbitrage::execution::orders::{ExitBasis, ExitOrder, UnwindLeg, UnwindOrder};
use crate::box_arbitrage::execution::synthetic::{closing_book, exit_policy};
use crate::box_arbitrage::strategy::box_math::{Forced, OpenBox, Role, evaluate_exit, plan_exit};
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{PRICE_UNITS_PER_RUPEE, Price};
use crate::dhan::depth_packets::DeepLevels;
use crate::dhan::feed_packets::{Depth, DepthSide};
use crate::market_data::deep::DeepQuote;
use crate::market_data::snapshot::EvaluationSnapshot;

const RUPEE: i64 = PRICE_UNITS_PER_RUPEE as i64;

fn quoting(ids: [i32; BOX_LEGS], depths: [Depth; BOX_LEGS]) -> Books {
    Books::Read(crate::dhan::quotes::Quotes {
        read: ids.into_iter().zip(depths).collect(),
        ..crate::dhan::quotes::Quotes::default()
    })
}

fn rungs(from: i64, step: i64) -> DeepLevels {
    std::array::from_fn(|level| DepthSide {
        price_units: Some(from + step * level as i64),
        quantity: 60,
        orders: 1,
    })
}

fn holding(books: Vec<DeepQuote>) -> Arc<EvaluationSnapshot> {
    use crate::box_arbitrage::watcher::support::{box_ladder, snapshot_with};
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    snapshot.deep = books;
    Arc::new(snapshot)
}

fn own_book(security_id: i32, depth: &Depth) -> DeepQuote {
    let bid = depth[0].bid.price_units.expect("a bid");
    let ask = depth[0].ask.price_units.expect("an ask");
    DeepQuote {
        at: 0,
        security_id,
        bids: rungs(bid, -RUPEE / 20),
        asks: rungs(ask, RUPEE / 20),
        live: true,
        revision: 1,
        age_us: Some(0),
    }
}

fn covered_exit(walk: bool) -> ExitOrder {
    let proposal = admitted(1_000_000).proposal;
    let position = OpenBox {
        direction: proposal.direction,
        width_units: proposal.width_units,
        quantity: proposal.quantity,
        filled_debit: proposal.debit,
        gross_edge_at_entry: proposal.gross_edge,
        expected_net_at_entry: proposal.expected_net,
        entry_charges_incurred: proposal.entry_charges,
    };
    let feed = closing_book();
    let mut policy = exit_policy();
    policy.depth_cover = std::num::NonZeroU32::new(2);
    policy.twenty_level_walk = walk;
    let closing = plan_exit(&position, &feed, &DHAN_NSE_OPTIONS).expect("the feed closes it");
    let economics =
        evaluate_exit(&position, &closing, &policy, Forced::No).expect("the exit prices");
    ExitOrder {
        intent: Arc::from("2026-10-01-000001"),
        reason: economics.reason.expect("the closing book signals an exit"),
        closing,
        security_ids: proposal.identity.security_ids,
        quotes: feed.map(|leg| leg.depth),
        closing_credit: economics.closing_credit,
        exit_charge_estimate: economics.exit_charge_estimate,
        net_pnl: economics.net_pnl,
        realisable_net: economics.realisable_net,
        card: DHAN_NSE_OPTIONS,
        order_type: crate::control::profiles::OrderType::Limit,
        aggressive_limit_ticks: 0,
        basis: ExitBasis {
            position,
            policy,
            forced: Forced::No,
            terms: feed.map(|leg| leg.terms),
            generation: 0,
            book_revisions: [0; BOX_LEGS],
        },
    }
}

async fn exited(walk: bool) -> Command {
    let order = covered_exit(walk);
    let ids = order.security_ids;
    let depths = closing_book().map(|leg| leg.depth);
    let stage = Arc::new(Scripted {
        books: Some(quoting(ids, depths)),
        snapshot: Some(holding(
            (0..BOX_LEGS)
                .map(|at| own_book(ids[at], &depths[at]))
                .collect(),
        )),
        ..Scripted::default()
    });
    let mut seen = through(stage, vec![(1, Command::Exit(Box::new(order)))]).await;
    assert_eq!(seen.len(), 1);
    seen.remove(0).command
}

#[tokio::test]
async fn an_exits_twenty_level_books_reach_its_confirmation_only_with_the_walk_on() {
    let Command::Exit(order) = exited(true).await else {
        panic!("the 20-level books hold twice the 100 held, so the exit goes");
    };
    let side = order.closing[0].side;
    let covered = crate::common::money::Quantity::from_units(200).expect("200");
    let bids_or_asks = own_book(0, &closing_book()[0].depth);
    let own = match side {
        Side::Buy => bids_or_asks.asks,
        Side::Sell => bids_or_asks.bids,
    };
    assert_eq!(
        Some(order.closing[0].limit_price),
        crate::common::depth::walk_resting(&own, side, covered)
            .and_then(|walked| walked.limit_price(order.basis.terms[0].tick_size_units)),
    );

    let Command::QuoteRefused(refusal) = exited(false).await else {
        panic!("with the walk off, Dhan's five levels cannot hold the cover");
    };
    assert!(refusal.detail.contains("EXT-7"), "{}", refusal.detail);
}

#[tokio::test]
async fn an_unwind_stays_within_dhans_five_levels_whatever_the_twenty_level_book_holds() {
    let depth = entry_book()[1].depth;
    let selling = UnwindLeg {
        role: Role::UpperCall,
        side: Side::Sell,
        security_id: 57_100,
        quantity_units: 150,
        limit: None,
        reference_turnover: Money::ZERO,
        depth,
        tick_units: 5_000,
    };
    let idle = |security_id| UnwindLeg {
        security_id,
        quantity_units: 0,
        ..selling
    };
    let ids = [57_101, 57_100, 57_102, 57_103];
    let unwind = Command::Unwind(Box::new(UnwindOrder {
        intent: Arc::from("2026-10-01-000002"),
        legs: [idle(ids[0]), selling, idle(ids[2]), idle(ids[3])],
        reference_credit: Money::ZERO,
        card: DHAN_NSE_OPTIONS,
    }));
    let stage = Arc::new(Scripted {
        books: Some(quoting(ids, [depth; BOX_LEGS])),
        snapshot: Some(holding(vec![own_book(57_100, &depth)])),
        ..Scripted::default()
    });

    let seen = through(stage, vec![(1, unwind)]).await;

    let [
        Ticketed {
            command: Command::Unwind(order),
            ..
        },
    ] = seen.as_slice()
    else {
        panic!("the unwind is forwarded: {seen:?}");
    };
    assert_eq!(
        order.legs[1].limit.map(Price::units),
        Some(99 * RUPEE),
        "150 units cross to the deepest of Dhan's five bids, never onto the 20-level book"
    );
}

#[tokio::test]
async fn a_confirmed_entry_carries_what_the_feed_the_20_level_book_and_the_quote_priced() {
    let placed = admitted(1_000_000);
    let books = placed.proposal.legs.map(|leg| leg.depth);
    let ids = placed.proposal.identity.security_ids;
    let deep = placed
        .proposal
        .legs
        .iter()
        .enumerate()
        .map(|(at, leg)| DeepQuote {
            at,
            ..own_book(leg.security_id, &leg.depth)
        })
        .collect();
    let mut snapshot = crate::box_arbitrage::watcher::support::snapshot_with(
        5,
        500,
        &crate::box_arbitrage::watcher::support::box_ladder,
    );
    snapshot.deep = deep;
    let stage = Arc::new(Scripted {
        books: Some(quoting(ids, books)),
        snapshot: Some(Arc::new(snapshot)),
        ..Scripted::default()
    });

    let mut seen = through(stage, vec![(1, Command::Enter(Box::new(placed)))]).await;

    let Command::Enter(order) = seen.remove(0).command else {
        panic!("the entry is measured and forwarded");
    };
    let sources = order
        .sources
        .expect("the pre-trade stage records its sources");
    assert_eq!(
        sources.quote_net_units,
        Some(order.proposal.expected_net.units())
    );
    assert!(
        sources.deep_passed.is_some(),
        "four live 20-level books were read"
    );
    assert!(
        sources
            .legs
            .iter()
            .all(|leg| leg.deep_turnover_units.is_some())
    );
}

fn skipping_with_books() -> (EntryOrder, EvaluationSnapshot) {
    let mut skipping = admitted(1_000_000);
    skipping.execution.quote_before_orders = false;
    skipping.quoting.twenty_decided = true;
    skipping.budgets.entry_gate = Money::from_rupees(-1_000_000);
    let mut snapshot = crate::box_arbitrage::watcher::support::snapshot_with(
        5,
        500,
        &crate::box_arbitrage::watcher::support::box_ladder,
    );
    snapshot.deep = skipping
        .proposal
        .legs
        .iter()
        .enumerate()
        .map(|(at, leg)| DeepQuote {
            at,
            ..own_book(leg.security_id, &leg.depth)
        })
        .collect();
    (skipping, snapshot)
}

#[tokio::test]
async fn a_quoted_batch_stops_before_a_quote_free_entry_so_it_is_never_quoted() {
    let (skipping, snapshot) = skipping_with_books();
    let stage = Arc::new(Scripted {
        snapshot: Some(Arc::new(snapshot)),
        ..Scripted::default()
    });

    let seen = through(
        stage,
        vec![
            (1, Command::Enter(Box::new(admitted(1_000_000)))),
            (2, Command::Enter(Box::new(skipping))),
        ],
    )
    .await;

    assert_eq!(
        seen.iter().map(|queued| queued.ticket).collect::<Vec<_>>(),
        vec![1, 2]
    );
    let Command::Enter(second) = &seen[1].command else {
        panic!("the 20-level entry is forwarded: {:?}", seen[1].command);
    };
    assert_eq!(
        second
            .sources
            .as_deref()
            .map(|sources| sources.quote_net_units),
        Some(None),
        "it went on its 20-level walk, not on the quote the first entry asked for"
    );
}

#[tokio::test]
async fn with_the_quote_off_a_20_level_entry_goes_without_a_call_and_ticket_order_holds() {
    let mut skipping = admitted(1_000_000);
    skipping.execution.quote_before_orders = false;
    skipping.quoting.twenty_decided = true;
    skipping.budgets.entry_gate = Money::from_rupees(-1_000_000);
    let deep = skipping
        .proposal
        .legs
        .iter()
        .enumerate()
        .map(|(at, leg)| DeepQuote {
            at,
            ..own_book(leg.security_id, &leg.depth)
        })
        .collect();
    let mut snapshot = crate::box_arbitrage::watcher::support::snapshot_with(
        5,
        500,
        &crate::box_arbitrage::watcher::support::box_ladder,
    );
    snapshot.deep = deep;
    let stage = Arc::new(Scripted {
        snapshot: Some(Arc::new(snapshot)),
        ..Scripted::default()
    });

    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(skipping))),
            (2, Command::Enter(Box::new(admitted(1_000_000)))),
        ],
    )
    .await;

    assert_eq!(
        seen.iter().map(|queued| queued.ticket).collect::<Vec<_>>(),
        vec![1, 2],
        "the executioner still sees the tickets in order"
    );
    let Command::Enter(first) = &seen[0].command else {
        panic!("the 20-level entry is forwarded: {:?}", seen[0].command);
    };
    let sources = first.sources.as_deref().expect("its sources are recorded");
    assert_eq!(sources.quote_net_units, None);
    assert_eq!(
        stage.asked.lock().expect("unpoisoned").len(),
        1,
        "only the second entry, decided on the feed, asked Dhan's quote"
    );
}
