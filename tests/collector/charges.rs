use super::*;

use crate::box_arbitrage::execution::records::Fill;
use crate::box_arbitrage::execution::support::{INTENT, entry, record, units};
use crate::common::fees::DHAN_NSE_OPTIONS;

fn live_fill(seq: u64, leg: usize, fill_id: &str, rupees: i64, quantity: u32) -> Record {
    record(
        seq,
        Event::Fill(Fill {
            intent: INTENT.to_owned(),
            phase: BoxPhase::Entry,
            leg,
            fill_id: fill_id.to_owned(),
            price_units: units(rupees),
            quantity_units: quantity,
        }),
    )
}

fn live_entry() -> Record {
    let mut intent = entry(45_000);
    intent.mode = Mode::Live;
    record(1, Event::EntryIntent(Box::new(intent)))
}

fn sell(order_id: &str, rupees: i64) -> LiveOrder {
    LiveOrder {
        order_id: order_id.to_owned(),
        side: Side::Sell,
        turnover: Money::from_rupees(rupees),
    }
}

fn charged_on_the_card(order: &LiveOrder) -> Charged {
    engine_charges(&DHAN_NSE_OPTIONS, order).expect("the card prices it")
}

#[test]
fn live_fills_are_grouped_by_the_order_their_id_names() {
    let records = vec![
        live_entry(),
        live_fill(2, 1, "5001:50", 100, 50),
        live_fill(3, 1, "5001:100", 101, 50),
        live_fill(4, 0, "5002:100", 350, 100),
    ];
    let side = |leg: usize| match &records[0].event {
        Event::EntryIntent(intent) => intent.legs[leg].side,
        _ => unreachable!(),
    };

    let orders = live_orders(&records);

    assert_eq!(orders.len(), 2);
    assert_eq!(orders[0].order_id, "5001");
    assert_eq!(orders[0].side, side(1));
    assert_eq!(orders[0].turnover, Money::from_rupees(100 * 50 + 101 * 50));
    assert_eq!(orders[1].turnover, Money::from_rupees(350 * 100));

    let mut paper = records.clone();
    if let Event::EntryIntent(intent) = &mut paper[0].event {
        intent.mode = Mode::Paper;
    }
    assert!(live_orders(&paper).is_empty(), "paper has nothing to check");
}

#[test]
fn an_order_is_compared_on_the_sum_of_its_trades_and_matches_within_rounding() {
    let order = sell("5001", 35_000);
    let card = charged_on_the_card(&order);
    let half = |money: Money| Money::from_units(money.units() / 2);
    let first = Charged {
        brokerage: card.brokerage,
        securities_transaction_tax: half(card.securities_transaction_tax),
        exchange_transaction: half(card.exchange_transaction),
        securities_board: half(card.securities_board),
        stamp_duty: card.stamp_duty,
        goods_and_services_tax: half(card.goods_and_services_tax),
    };
    let rest = |whole: Money, part: Money| whole.sub(part).expect("no overflow");
    let second = Charged {
        brokerage: Money::ZERO,
        securities_transaction_tax: rest(
            card.securities_transaction_tax,
            first.securities_transaction_tax,
        ),
        exchange_transaction: rest(card.exchange_transaction, first.exchange_transaction),
        securities_board: rest(card.securities_board, first.securities_board),
        stamp_duty: Money::ZERO,
        goods_and_services_tax: rest(card.goods_and_services_tax, first.goods_and_services_tax),
    };
    let trades = vec![
        Trade {
            order_id: "5001".to_owned(),
            charged: first,
        },
        Trade {
            order_id: "5001".to_owned(),
            charged: second,
        },
    ];

    let check = reconcile("2026-09-30", 1, &[order], &trades, &DHAN_NSE_OPTIONS);

    assert_eq!((check.orders_compared, check.orders_waiting), (1, 0));
    assert!(
        check.heads.iter().all(|head| head.matches),
        "{:?}",
        check.heads
    );
    assert!(check.heads.iter().all(|head| head.implied.is_none()));
}

#[test]
fn a_head_beyond_rounding_shows_the_rate_dhan_implies_and_stt_is_held_to_the_rupee() {
    let order = sell("5001", 35_000);
    let card = charged_on_the_card(&order);
    let with_stt = |extra_paise: i64| {
        vec![Trade {
            order_id: "5001".to_owned(),
            charged: Charged {
                securities_transaction_tax: card
                    .securities_transaction_tax
                    .add(Money::from_paise(extra_paise))
                    .expect("no overflow"),
                ..card
            },
        }]
    };
    let stt = |check: &ChargeCheck| {
        check
            .heads
            .iter()
            .find(|head| head.head == "securities transaction tax")
            .cloned()
            .expect("the STT head")
    };

    let within = reconcile(
        "2026-09-30",
        1,
        std::slice::from_ref(&order),
        &with_stt(50),
        &DHAN_NSE_OPTIONS,
    );
    assert!(stt(&within).matches, "fifty paise is inside STT's rupee");

    let beyond = reconcile("2026-09-30", 1, &[order], &with_stt(500), &DHAN_NSE_OPTIONS);
    let head = stt(&beyond);
    assert!(!head.matches);
    assert_eq!(head.difference, "5.00");
    assert!(
        head.implied
            .as_deref()
            .is_some_and(|rate| rate.ends_with("% of sales")),
        "{head:?}"
    );
}

#[test]
fn an_order_dhan_has_not_reported_yet_waits_and_is_read_again_later() {
    let reported = sell("5001", 35_000);
    let later = sell("5002", 10_000);
    let trades = vec![Trade {
        order_id: "5001".to_owned(),
        charged: charged_on_the_card(&reported),
    }];

    let check = reconcile(
        "2026-09-30",
        1,
        &[reported, later],
        &trades,
        &DHAN_NSE_OPTIONS,
    );

    assert_eq!(check.live_orders, 2);
    assert_eq!(check.orders_compared, 1);
    assert_eq!(check.orders_waiting, 1);

    let none = reconcile(
        "2026-09-30",
        1,
        &[sell("5003", 1_000)],
        &[],
        &DHAN_NSE_OPTIONS,
    );
    assert!(
        none.heads.is_empty(),
        "nothing compared, so no head is claimed to match"
    );
}
