use crate::box_arbitrage::execution::records::{
    Acknowledged, BoxPhase, Dispatched, EntryIntent, Established, Event, ExitIntent, Fill,
    JOURNAL_VERSION, LegIntent, MarginBasis, Mode, Record, correlation,
};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Direction, ExitReason, Role};
use crate::common::depth::Side;
use crate::control::profiles::{ExecutionSettings, OrderType, ProductKind, Validity};
use crate::dhan::feed_packets::{Depth, DepthLevel, DepthSide};

pub(crate) const INTENT: &str = "2026-09-23-000001";
pub(crate) const QUANTITY: u32 = 100;
pub(crate) const SECURITY_IDS: [i32; BOX_LEGS] = [90_001, 90_002, 90_003, 90_004];

pub(crate) const fn units(rupees: i64) -> i64 {
    rupees * 100_000
}

pub(crate) fn leg_intent(at: usize, side: Side, limit_rupees: i64, quantity: u32) -> LegIntent {
    LegIntent {
        role: Role::ORDER[at],
        side,
        security_id: SECURITY_IDS[at],
        limit_units: units(limit_rupees),
        quantity_units: quantity,
        reference_turnover_units: i128::from(units(limit_rupees)) * i128::from(quantity),
    }
}

pub(crate) fn long_legs() -> [LegIntent; BOX_LEGS] {
    [
        leg_intent(0, Side::Buy, 351, QUANTITY),
        leg_intent(1, Side::Sell, 99, QUANTITY),
        leg_intent(2, Side::Buy, 331, QUANTITY),
        leg_intent(3, Side::Sell, 103, QUANTITY),
    ]
}

pub(crate) fn settings() -> ExecutionSettings {
    ExecutionSettings {
        box_versus_broker_delta: false,
        lot_multiplier: 1,
        carry_overnight: false,
        close_by_ist_minute: 15 * 60 + 15,
        entries_stop_ist_minute: None,
        confirmation_poll_percent: Some(80),
        rewind_percent: Some(10),
        order_stream_tail_ms: Some(30_000),
        retry_percent: Some(90),
        retry_attempts: Some(0),
        buy_first_dispatch: true,
        leg_gap_ms: 0,
        order_type: OrderType::Limit,
        aggressive_limit_ticks: 0,
        validity: Validity::Day,
        product: ProductKind::Margin,
        quote_before_orders: true,
    }
}

pub(crate) fn entry(margin_rupees: i64) -> EntryIntent {
    let execution = settings();
    EntryIntent {
        intent: INTENT.to_owned(),
        box_key: "TEST|2026-10-29|2400000000|2450000000|long".to_owned(),
        mode: Mode::Paper,
        symbol: "TEST".to_owned(),
        expiry: "2026-10-29".to_owned(),
        direction: Direction::Long,
        lower_strike_units: units(24_000),
        upper_strike_units: units(24_500),
        width_units: units(500),
        quantity_units: QUANTITY,
        legs: long_legs(),
        order_type: execution.order_type,
        validity: execution.validity,
        product: execution.product,
        buy_first: execution.buy_first_dispatch,
        leg_gap_ms: 0,
        stock_option: false,
        margin_units: i128::from(units(margin_rupees)),
        margin_basis: MarginBasis::Estimated,
        cached_margin_units: None,
        debit_units: i128::from(units(48_000)),
        gross_edge_units: i128::from(units(2_000)),
        entry_charges_units: i128::from(units(150)),
        exit_charge_estimate_units: i128::from(units(200)),
        expected_net_units: i128::from(units(1_250)),
        rate_card_version: "test-card".to_owned(),
        profile_revision: Some(7),
        sources: None,
        margin_estimate: None,
    }
}

pub(crate) fn record(seq: u64, event: Event) -> Record {
    Record {
        v: JOURNAL_VERSION,
        seq,
        at_ms: 1_790_000_000_000 + i64::from(seq as u32),
        event,
    }
}

pub(crate) fn dispatched(leg: usize, phase: BoxPhase) -> Event {
    Event::Dispatched(Dispatched {
        intent: INTENT.to_owned(),
        phase,
        leg,
        correlation: correlation(INTENT, phase, u32::from(phase != BoxPhase::Entry), leg),
    })
}

pub(crate) fn fill(
    leg: usize,
    phase: BoxPhase,
    at: usize,
    price_rupees: i64,
    quantity: u32,
) -> Event {
    Event::Fill(Fill {
        intent: INTENT.to_owned(),
        phase,
        leg,
        fill_id: format!("{INTENT}-{}-{leg}-{at}", phase.label()),
        price_units: units(price_rupees),
        quantity_units: quantity,
    })
}

pub(crate) fn depth_of(bids: &[(i64, u32)], asks: &[(i64, u32)]) -> Depth {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().enumerate() {
        let bid = bids.get(level).copied();
        let ask = asks.get(level).copied();
        *entry = DepthLevel {
            bid: side_of(bid),
            ask: side_of(ask),
        };
    }
    depth
}

fn side_of(level: Option<(i64, u32)>) -> DepthSide {
    match level {
        Some((rupees, quantity)) => DepthSide {
            price_units: Some(units(rupees)),
            quantity,
            orders: 1,
        },
        None => DepthSide {
            price_units: None,
            quantity: 0,
            orders: 0,
        },
    }
}

pub(crate) fn entry_legs_filled() -> Vec<Record> {
    let mut records = vec![record(1, Event::EntryIntent(Box::new(entry(45_000))))];
    let mut seq = 2;
    for (leg, price) in [(0, 351), (1, 99), (2, 331), (3, 103)] {
        records.push(record(seq, dispatched(leg, BoxPhase::Entry)));
        seq += 1;
        records.push(record(
            seq,
            Event::Acknowledged(Acknowledged {
                intent: INTENT.to_owned(),
                phase: BoxPhase::Entry,
                leg,
                broker_ref: format!("broker-{leg}"),
            }),
        ));
        seq += 1;
        records.push(record(seq, fill(leg, BoxPhase::Entry, 0, price, QUANTITY)));
        seq += 1;
    }
    records
}

pub(crate) fn filled_debit_units() -> i128 {
    let per_unit = 351 - 99 + 331 - 103;
    i128::from(per_unit) * 100_000 * i128::from(QUANTITY)
}

pub(crate) fn established(seq: u64) -> Record {
    record(
        seq,
        Event::Established(Established {
            intent: INTENT.to_owned(),
            filled_debit_units: filled_debit_units(),
            entry_charges_units: 15_000_000,
            gross_edge_units: 200_000_000,
            expected_net_units: 125_000_000,
        }),
    )
}

pub(crate) fn exit_records(book_len: u64) -> Vec<Record> {
    let closing = [
        leg_intent(0, Side::Sell, 352, QUANTITY),
        leg_intent(1, Side::Buy, 100, QUANTITY),
        leg_intent(2, Side::Sell, 352, QUANTITY),
        leg_intent(3, Side::Buy, 108, QUANTITY),
    ];
    let mut records = vec![record(
        book_len + 1,
        Event::ExitIntent(ExitIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            reason: ExitReason::EdgeConverged,
            order_type: OrderType::Limit,
            legs: closing,
            closing_credit_units: exit_credit_units(),
            exit_charge_estimate_units: 20_000_000,
            net_pnl_units: 0,
            realisable_net_units: 0,
        }),
    )];
    let mut seq = book_len + 2;
    for (leg, price) in [(0, 352), (1, 100), (2, 352), (3, 108)] {
        records.push(record(seq, dispatched(leg, BoxPhase::Exit)));
        seq += 1;
        records.push(record(seq, fill(leg, BoxPhase::Exit, 0, price, QUANTITY)));
        seq += 1;
    }
    records
}

pub(crate) fn exit_credit_units() -> i128 {
    let per_unit = 352 - 100 + 352 - 108;
    i128::from(per_unit) * 100_000 * i128::from(QUANTITY)
}

pub(crate) fn unwind_legs(units: [u32; 4]) -> [LegIntent; 4] {
    [
        leg_intent(0, Side::Sell, 340, units[0]),
        leg_intent(1, Side::Buy, 110, units[1]),
        leg_intent(2, Side::Sell, 320, units[2]),
        leg_intent(3, Side::Buy, 115, units[3]),
    ]
}

pub(crate) fn stranded() -> crate::box_arbitrage::execution::book::Book {
    let records = vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(3, fill(0, BoxPhase::Entry, 0, 351, 40)),
        record(
            4,
            Event::Aborted(crate::box_arbitrage::execution::records::Aborted {
                intent: INTENT.to_owned(),
                detail: "one leg filled".to_owned(),
                residual_units: [40, 0, 0, 0],
                charges_units: 2_000_000,
            }),
        ),
    ];
    crate::box_arbitrage::execution::book::Book::replay(&records).expect("the abort replays")
}

#[derive(Debug, Default)]
pub(crate) struct ScriptedVenue {
    pub(crate) placed: std::sync::Mutex<Vec<crate::box_arbitrage::execution::venue::VenueLeg>>,
    pub(crate) cancelled: std::sync::Mutex<Vec<String>>,
    pub(crate) scripted: std::sync::Mutex<
        std::collections::BTreeMap<String, crate::box_arbitrage::execution::venue::Placed>,
    >,
    pub(crate) reads: std::sync::Mutex<
        std::collections::BTreeMap<String, crate::dhan::orders::updates::OrderUpdate>,
    >,
}

impl ScriptedVenue {
    pub(crate) fn placed(&self) -> Vec<crate::box_arbitrage::execution::venue::VenueLeg> {
        self.placed.lock().expect("unpoisoned").clone()
    }

    pub(crate) fn script(
        &self,
        correlation: &str,
        outcome: crate::box_arbitrage::execution::venue::Placed,
    ) {
        self.scripted
            .lock()
            .expect("unpoisoned")
            .insert(correlation.to_owned(), outcome);
    }

    pub(crate) fn answer_read(&self, update: crate::dhan::orders::updates::OrderUpdate) {
        let tag = update
            .correlation
            .clone()
            .expect("a read names its correlation");
        self.reads.lock().expect("unpoisoned").insert(tag, update);
    }
}

pub(crate) fn broker_ref_of(correlation: &str) -> String {
    format!("live-{correlation}")
}

impl crate::box_arbitrage::execution::venue::Venue for ScriptedVenue {
    fn place(
        &self,
        leg: crate::box_arbitrage::execution::venue::VenueLeg,
    ) -> futures_util::future::BoxFuture<'_, crate::box_arbitrage::execution::venue::Placed> {
        let outcome = self
            .scripted
            .lock()
            .expect("unpoisoned")
            .remove(&leg.correlation)
            .unwrap_or_else(
                || crate::box_arbitrage::execution::venue::Placed::Accepted {
                    broker_ref: broker_ref_of(&leg.correlation),
                },
            );
        self.placed.lock().expect("unpoisoned").push(leg);
        Box::pin(async move { outcome })
    }

    fn cancel(
        &self,
        broker_ref: String,
    ) -> futures_util::future::BoxFuture<'_, crate::dhan::orders::desk::Withdrawal> {
        self.cancelled
            .lock()
            .expect("unpoisoned")
            .push(broker_ref.clone());
        Box::pin(async move {
            crate::dhan::orders::desk::Withdrawal::Cancelled {
                order_id: broker_ref,
            }
        })
    }

    fn read(
        &self,
        correlation: String,
    ) -> futures_util::future::BoxFuture<'_, Option<crate::dhan::orders::updates::OrderUpdate>>
    {
        let found = self
            .reads
            .lock()
            .expect("unpoisoned")
            .get(&correlation)
            .cloned();
        Box::pin(async move { found })
    }
}

pub(crate) fn broker_says(
    leg: &crate::box_arbitrage::execution::venue::VenueLeg,
    status: crate::dhan::orders::reply::Status,
    filled: u32,
    average_units: Option<i64>,
) -> crate::dhan::orders::updates::OrderUpdate {
    crate::dhan::orders::updates::OrderUpdate {
        source: crate::dhan::orders::updates::Source::Stream,
        order_id: broker_ref_of(&leg.correlation),
        correlation: Some(leg.correlation.clone()),
        stated: crate::dhan::orders::reply::Stated::Known(status),
        quantity_units: Some(leg.quantity_units),
        filled_units: Some(filled),
        average_price_units: average_units,
        reason_code: None,
        reason: None,
    }
}

pub(crate) fn twice_unwound() -> Vec<crate::box_arbitrage::execution::records::Record> {
    let mut records = vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(3, fill(0, BoxPhase::Entry, 0, 351, 40)),
        record(
            4,
            Event::Aborted(crate::box_arbitrage::execution::records::Aborted {
                intent: INTENT.to_owned(),
                detail: "one leg filled".to_owned(),
                residual_units: [40, 0, 0, 0],
                charges_units: 2_000_000,
            }),
        ),
    ];
    for (seq, event) in [
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs([40, 0, 0, 0]),
            reference_credit_units: 0,
        }),
        dispatched(0, BoxPhase::Unwind),
        fill(0, BoxPhase::Unwind, 0, 340, 20),
        Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
            intent: INTENT.to_owned(),
            attempt: 1,
            offset_units: [20, 0, 0, 0],
            residual_units: [20, 0, 0, 0],
            credit_units: i128::from(340 * 100_000) * 20,
            charges_units: 0,
            realised_net_units: None,
        }),
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 2,
            legs: unwind_legs([20, 0, 0, 0]),
            reference_credit_units: 0,
        }),
    ]
    .into_iter()
    .enumerate()
    {
        records.push(record(5 + seq as u64, event));
    }
    records
}
