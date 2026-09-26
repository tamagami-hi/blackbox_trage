use super::*;
use crate::box_arbitrage::execution::orders::{Command, ExitOrder};
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::strategy::box_math::{ClosingLeg, ExitReason};
use crate::common::depth::Side;
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, Price};

fn entry() -> Command {
    Command::Enter(Box::new(order(&entry_book()).expect("the fixture prices")))
}

fn entry_margin() -> Money {
    order(&entry_book())
        .expect("the fixture prices")
        .margin
        .amount
}

fn exit(intent: &str) -> Command {
    Command::Exit(Box::new(ExitOrder {
        intent: Arc::from(intent),
        reason: ExitReason::EdgeConverged,
        closing: std::array::from_fn(|at| ClosingLeg {
            side: if at % 2 == 0 { Side::Sell } else { Side::Buy },
            turnover: Money::from_rupees(1_000),
            limit_price: Price::from_units(35_200_000).expect("a fixture price"),
            charges: Money::from_rupees(20),
        }),
        security_ids: [70_001, 70_002, 70_003, 70_004],
        quotes: [crate::dhan::feed_packets::Depth::default(); 4],
        closing_credit: Money::from_rupees(49_600),
        exit_charge_estimate: Money::from_rupees(200),
        net_pnl: Money::ZERO,
        realisable_net: Money::ZERO,
        card: DHAN_NSE_OPTIONS,
        order_type: crate::control::profiles::OrderType::Limit,
        aggressive_limit_ticks: 0,
        basis: crate::box_arbitrage::strategy::fixtures::exit_basis(),
    }))
}

#[test]
fn tickets_follow_the_queue_and_a_full_queue_issues_none() {
    let (line, mut queue) = CommandLine::new(2);

    assert_eq!(line.send(entry()), Sent::Queued(1));
    assert_eq!(line.send(exit("2026-09-23-000001")), Sent::Queued(2));
    assert_eq!(line.send(exit("2026-09-23-000002")), Sent::Full);

    assert_eq!(queue.try_recv().expect("the first is queued").ticket, 1);
    assert_eq!(queue.try_recv().expect("the second is queued").ticket, 2);
    assert_eq!(
        line.send(Command::RequestUnwind(Arc::from("2026-09-23-000003"))),
        Sent::Queued(3),
        "a dropped command must not consume a ticket, or processed would skip one"
    );

    let flight = line.in_flight(0);
    assert_eq!(flight.commands, 3);
    assert_eq!(flight.dropped, 1);
    assert!(!flight.holds_exit("2026-09-23-000002"));
}

#[test]
fn an_entry_holds_its_box_and_its_margin_until_its_ticket_is_processed() {
    let (line, _queue) = CommandLine::new(8);
    let Command::Enter(placed) = entry() else {
        panic!("the fixture is an entry");
    };
    let key = placed.proposal.identity.box_key.clone();
    line.send(Command::Enter(placed));
    line.send(exit("2026-09-23-000001"));

    let queued = line.in_flight(0);
    assert!(queued.holds_entry(&key));
    assert!(queued.holds_exit("2026-09-23-000001"));
    assert_eq!(queued.margin, Some(entry_margin()));

    let after_entry = line.in_flight(1);
    assert!(!after_entry.holds_entry(&key));
    assert_eq!(after_entry.margin, Some(Money::ZERO));
    assert!(after_entry.holds_exit("2026-09-23-000001"));

    let after_both = line.in_flight(2);
    assert_eq!(after_both.commands, 0);
    assert!(!after_both.holds_exit("2026-09-23-000001"));
}

#[test]
fn a_closed_line_queues_nothing_and_holds_nothing() {
    let line = detached();
    assert_eq!(line.send(entry()), Sent::Closed);
    let flight = line.in_flight(0);
    assert_eq!(flight.commands, 0);
    assert_eq!(flight.margin, Some(Money::ZERO));
}

#[test]
fn an_underlying_is_named_by_the_symbol_before_the_first_bar_only() {
    assert!(names_underlying("NIFTY|2026-10-29|1|2|long", "NIFTY"));
    assert!(
        !names_underlying("NIFTYNXT50|2026-10-29|1|2|long", "NIFTY"),
        "a symbol that merely starts the same is another underlying"
    );
    assert!(
        !names_underlying("NIFTY", "NIFTY"),
        "a bare symbol is not a box key"
    );

    let (line, _queue) = CommandLine::new(8);
    let queued = entry();
    let key = queued.key().to_owned();
    assert!(matches!(line.send(queued), Sent::Queued(_)));
    let symbol = key.split('|').next().expect("a symbol");
    assert!(line.in_flight(0).holds_underlying(symbol));
    assert!(!line.in_flight(0).holds_underlying("ANOTHER"));
}
