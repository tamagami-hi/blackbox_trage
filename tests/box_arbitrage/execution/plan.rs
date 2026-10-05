use super::*;
use crate::box_arbitrage::execution::orders::{
    BoxIdentity, EntryOrder, EntryProposal, ExitOrder, MarginHold, Pricing, Quoting,
};
use crate::box_arbitrage::execution::records::{BoxPhase, MarginBasis, correlation};
use crate::box_arbitrage::execution::support::{QUANTITY, SECURITY_IDS, settings, units};
use crate::box_arbitrage::strategy::box_math::{
    BoxRequest, ClosingLeg, Direction, EntryBudgets, ExitReason, Role, evaluate_entry,
};
use crate::common::depth::Side;
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, Price, Quantity};
use crate::control::profiles::OrderType;
use crate::dhan::orders::request::{MAX_CORRELATION_CHARS, check_correlation};

fn identity() -> BoxIdentity {
    BoxIdentity {
        box_key: "TEST|2026-10-29|2400000000|2450000000|long".to_owned(),
        symbol: "TEST".to_owned(),
        expiry: "2026-10-29".to_owned(),
        lower_strike_units: units(24_000),
        upper_strike_units: units(24_500),
        security_ids: SECURITY_IDS,
        stock_option: false,
    }
}

fn budgets() -> EntryBudgets {
    EntryBudgets {
        entry_slippage: Money::from_rupees(250),
        exit_slippage: Money::from_rupees(250),
        safety_buffer: Money::from_rupees(150),
        entry_gate: Money::from_rupees(1_200),
    }
}

fn order(direction: Direction) -> EntryOrder {
    let quotes = crate::box_arbitrage::strategy::report::example_legs();
    let request = BoxRequest {
        legs: &quotes,
        lower_strike_units: units(24_000),
        upper_strike_units: units(24_500),
        direction,
        lot_multiplier: 1,
    };
    let economics =
        evaluate_entry(&request, &DHAN_NSE_OPTIONS, &budgets()).expect("the fixture prices");
    EntryOrder {
        proposal: EntryProposal::from_economics(identity(), &economics, &quotes),
        margin: MarginHold {
            amount: Money::from_rupees(45_000),
            basis: MarginBasis::Estimated,
            cached: Money::from_rupees(45_000),
            headroom: None,
            estimate: None,
        },
        budgets: budgets(),
        execution: settings(),
        card: DHAN_NSE_OPTIONS,
        profile_revision: Some(3),
        tick_at: None,
        sources: None,
        quoting: Quoting {
            tick_size_units: quotes[0].terms.tick_size_units,
            pricing: Pricing::Depth { pad_percent: 0 },
            generation: 1,
            book_revisions: [0; BOX_LEGS],
        },
    }
}

#[test]
fn a_correlation_id_fits_what_the_broker_accepts() {
    let intent = crate::box_arbitrage::execution::records::intent_id("2026-09-23", 999_999);
    for leg in 0..4 {
        for (phase, attempt) in [
            (BoxPhase::Entry, 0),
            (BoxPhase::Exit, 9),
            (BoxPhase::Unwind, 9),
        ] {
            let tag = correlation(&intent, phase, attempt, leg);
            assert!(
                tag.chars().count() <= MAX_CORRELATION_CHARS,
                "{tag} is {} characters",
                tag.chars().count()
            );
            assert!(
                check_correlation(&tag).is_ok(),
                "{tag} is not a correlation id the broker accepts"
            );
        }
    }
}

#[test]
fn an_entry_intent_carries_the_tick_rounded_limit_and_the_reference_turnover() {
    let placed = order(Direction::Long);
    let intent = entry_intent("2026-09-23-000001".to_owned(), Mode::Paper, &placed);

    assert_eq!(intent.mode, Mode::Paper);
    assert_eq!(intent.margin_basis, MarginBasis::Estimated);
    assert_eq!(intent.profile_revision, Some(3));
    assert_eq!(intent.quantity_units, placed.proposal.quantity.units());
    for (at, leg) in intent.legs.iter().enumerate() {
        assert_eq!(leg.role, Role::ORDER[at]);
        assert_eq!(leg.security_id, SECURITY_IDS[at]);
        assert_eq!(leg.quantity_units, placed.proposal.quantity.units());
        assert_eq!(leg.limit_units, placed.proposal.legs[at].limit.units());
        assert_eq!(
            leg.reference_turnover_units,
            placed.proposal.legs[at].reference_turnover.units()
        );
        assert_eq!(leg.limit_units % 5_000, 0);
    }
    assert_eq!(intent.debit_units, placed.proposal.debit.units());
    assert_eq!(
        intent.expected_net_units,
        placed.proposal.expected_net.units()
    );
    assert_eq!(
        intent.rate_card_version,
        placed.proposal.rate_card_version.label()
    );
}

#[test]
fn a_recorded_intent_never_carries_a_live_mode_it_was_not_given() {
    let placed = order(Direction::Short);
    let intent = entry_intent("2026-09-23-000002".to_owned(), Mode::Paper, &placed);
    assert_eq!(intent.mode, Mode::Paper);
    assert_eq!(intent.direction, Direction::Short);
}

fn closing_order(reason: ExitReason) -> ExitOrder {
    ExitOrder {
        intent: std::sync::Arc::from("2026-09-23-000003"),
        reason,
        closing: std::array::from_fn(|at| ClosingLeg {
            side: if at % 2 == 0 { Side::Sell } else { Side::Buy },
            turnover: Money::from_rupees(1_000),
            limit_price: Price::from_units(units(350)).expect("the fixture limit is a price"),
            charges: Money::from_rupees(20),
        }),
        security_ids: SECURITY_IDS,
        quotes: [crate::dhan::feed_packets::Depth::default(); 4],
        closing_credit: Money::from_rupees(50_000),
        exit_charge_estimate: Money::from_rupees(200),
        net_pnl: Money::from_rupees(1_400),
        realisable_net: Money::from_rupees(1_200),
        card: crate::common::fees::DHAN_NSE_OPTIONS,
        order_type: crate::box_arbitrage::execution::plan::exit_order_type(OrderType::Limit),
        aggressive_limit_ticks: 0,
        basis: crate::box_arbitrage::strategy::fixtures::exit_basis(),
    }
}

#[test]
fn a_drain_exit_is_a_limit_like_every_other_order() {
    let intent = exit_intent(
        "2026-09-23-000003".to_owned(),
        1,
        Quantity::from_units(QUANTITY).expect("the fixture quantity is positive"),
        &closing_order(ExitReason::Drain),
    );
    assert_eq!(intent.reason, ExitReason::Drain);
    assert_eq!(
        intent.order_type,
        OrderType::Limit,
        "ORD-1: no MARKET drain"
    );
}

#[test]
fn every_exit_taken_on_its_merits_keeps_its_limit() {
    for reason in [
        ExitReason::EdgeConverged,
        ExitReason::ProfitCapture,
        ExitReason::ExpirySafety,
    ] {
        let intent = exit_intent(
            "2026-09-23-000004".to_owned(),
            1,
            Quantity::from_units(QUANTITY).expect("the fixture quantity is positive"),
            &closing_order(reason),
        );
        assert_eq!(
            intent.order_type,
            OrderType::Limit,
            "{} was not dispatched at a limit",
            reason.label()
        );
    }
}

#[test]
fn a_drain_takes_its_limit_on_the_first_attempt_and_one_tick_deeper_on_each_after() {
    let order = closing_order(ExitReason::Drain);
    let tick = order.basis.terms[0].tick_size_units;
    let quantity = Quantity::from_units(QUANTITY).expect("the fixture quantity is positive");
    for attempt in [1_u32, 2, 4] {
        let intent = exit_intent("2026-09-23-000005".to_owned(), attempt, quantity, &order);
        let deeper = i64::from(attempt - 1) * tick;
        for (at, leg) in intent.legs.iter().enumerate() {
            let limit = order.closing[at].limit_price.units();
            let expected = match leg.side {
                Side::Buy => limit + deeper,
                Side::Sell => limit - deeper,
            };
            assert_eq!(leg.limit_units, expected, "attempt {attempt}, leg {at}");
        }
    }
}

#[test]
fn an_exit_on_its_merits_keeps_its_limit_on_every_attempt() {
    let order = closing_order(ExitReason::EdgeConverged);
    let quantity = Quantity::from_units(QUANTITY).expect("the fixture quantity is positive");
    let intent = exit_intent("2026-09-23-000006".to_owned(), 3, quantity, &order);
    for (at, leg) in intent.legs.iter().enumerate() {
        assert_eq!(leg.limit_units, order.closing[at].limit_price.units());
    }
}

#[test]
fn an_aggressive_limit_gives_the_walked_price_room_and_a_plain_limit_does_not() {
    let walked = Price::from_units(units(100)).expect("a price");
    let tick = 5_000;
    assert_eq!(
        priced_limit(walked, Side::Buy, OrderType::Limit, 3, tick),
        Some(walked)
    );
    assert_eq!(
        priced_limit(walked, Side::Buy, OrderType::AggressiveLimit, 3, tick).map(Price::units),
        Some(units(100) + 15_000),
        "a buy pays up to three ticks more"
    );
    assert_eq!(
        priced_limit(walked, Side::Sell, OrderType::AggressiveLimit, 3, tick).map(Price::units),
        Some(units(100) - 15_000),
        "a sell accepts up to three ticks less"
    );
    let cheap = Price::from_units(10_000).expect("a price");
    assert_eq!(
        priced_limit(cheap, Side::Sell, OrderType::AggressiveLimit, 5, tick).map(Price::units),
        Some(tick),
        "a sell is never priced below one tick"
    );
    assert_eq!(
        priced_limit(walked, Side::Buy, OrderType::AggressiveLimit, 3, 0),
        None
    );
}

#[test]
fn each_failed_unwind_attempt_prices_a_tick_deeper_and_the_first_takes_the_book() {
    let bid = Price::from_units(655_000).expect("the 6.55 bid seen for 57100");
    let tick = 5_000;
    assert_eq!(escalated(bid, Side::Sell, tick, 1), Some(bid));
    assert_eq!(
        escalated(bid, Side::Sell, tick, 12).map(Price::units),
        Some(600_000),
        "the twelfth attempt reaches the 6.00 that filled after 72 identical 6.55 sells"
    );
    assert_eq!(
        escalated(bid, Side::Buy, tick, 3).map(Price::units),
        Some(665_000),
        "a buy pays up"
    );
    assert_eq!(
        escalated(bid, Side::Sell, tick, 500).map(Price::units),
        Some(tick),
        "a sell is never priced below one tick"
    );
    assert_eq!(
        escalated(bid, Side::Sell, 0, 9),
        Some(bid),
        "with no known tick the price is left alone"
    );
}

#[test]
fn the_entry_intent_journals_what_each_source_priced_the_box_at() {
    use crate::box_arbitrage::execution::records::{EntrySources, QuotedBook, SourcedLeg};
    let mut sourced = order(Direction::Long);
    let sources = EntrySources {
        feed_net_units: 1,
        quote_net_units: Some(3),
        legs: [SourcedLeg {
            feed_turnover_units: 4,
            quote_turnover_units: Some(6),
            quoted: Some(QuotedBook {
                resting: [
                    [1_440_000, 3_175],
                    [1_445_000, 1_000],
                    [0, 0],
                    [0, 0],
                    [0, 0],
                ],
                last_price_units: Some(1_430_000),
                last_trade_at_s: Some(1_791_190_541),
                volume: Some(46_750),
            }),
        }; BOX_LEGS],
        quoted_at_ms: Some(1_791_190_542_000),
    };
    let written = serde_json::to_string(&sources).expect("the sources serialise");
    assert_eq!(
        serde_json::from_str::<EntrySources>(&written).expect("and read back"),
        sources,
        "each leg's quoted book, last trade and the quote's time survive the journal"
    );
    let before = r#"{"feed_net_units":1,"quote_net_units":3,"legs":[
        {"feed_turnover_units":4,"quote_turnover_units":6},
        {"feed_turnover_units":4,"quote_turnover_units":6},
        {"feed_turnover_units":4,"quote_turnover_units":6},
        {"feed_turnover_units":4,"quote_turnover_units":6}]}"#;
    let older: EntrySources = serde_json::from_str(before).expect("a journal written before reads");
    assert_eq!(older.quoted_at_ms, None);
    assert_eq!(older.legs[0].quoted, None);
    assert!(
        !serde_json::to_string(&older)
            .expect("serialises")
            .contains("quoted"),
        "a record with no quote evidence is written as it always was"
    );
    sourced.sources = Some(Box::new(sources));
    sourced.margin.estimate = Some(crate::box_arbitrage::execution::orders::MarginEstimate {
        amount: Money::from_rupees(40_000),
        observed_at_ms: 1_790_000_000_000,
    });

    let journalled = entry_intent("2026-10-01-000001".to_owned(), Mode::Paper, &sourced);
    assert_eq!(journalled.sources.as_deref(), Some(&sources));
    assert_eq!(
        journalled
            .margin_estimate
            .map(|estimate| (estimate.units, estimate.observed_at_ms)),
        Some((Money::from_rupees(40_000).units(), 1_790_000_000_000)),
        "Margin Sense's estimate and its age beside the exact figure (MRG-10)"
    );

    let line = serde_json::to_value(&journalled).expect("serialises");
    let mut older = line.clone();
    older.as_object_mut().expect("an object").remove("sources");
    let read: EntryIntent = serde_json::from_value(older).expect("an older journal line reads");
    assert_eq!(read.sources, None);
}
