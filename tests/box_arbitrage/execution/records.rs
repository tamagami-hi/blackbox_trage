use super::*;
use crate::box_arbitrage::execution::support::{INTENT, entry, record};

const CORE_ROOT: &str = "src/box_arbitrage/execution";

const NETWORK_MARKERS: [&str; 5] = [
    "reqwest",
    "access_token",
    "margincalculator",
    "http",
    "Client",
];

#[test]
fn the_record_envelope_round_trips_with_its_money_intact() {
    let original = record(4, Event::EntryIntent(Box::new(entry(45_000))));
    let encoded = serde_json::to_string(&original).expect("the record encodes");
    let decoded: Record = serde_json::from_str(&encoded).expect("the record decodes");
    assert_eq!(decoded, original);
    assert!(encoded.contains("\"entry_intent\""));
    assert!(encoded.contains("\"margin_units\":4500000000"));
}

#[test]
fn every_event_reports_the_intent_it_belongs_to() {
    let events = [
        Event::EntryIntent(Box::new(entry(45_000))),
        Event::Dispatched(Dispatched {
            intent: INTENT.to_owned(),
            phase: BoxPhase::Entry,
            leg: 0,
            correlation: "c".to_owned(),
        }),
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: crate::box_arbitrage::strategy::box_math::ExitReason::ProfitCapture,
            exit_credit_units: 1,
            charges_incurred_units: 1,
            realised_net_units: 1,
        }),
        Event::Intervention(Intervention {
            intent: INTENT.to_owned(),
            detail: "d".to_owned(),
            exit_charges_units: 0,
        }),
    ];
    for event in events {
        assert_eq!(event.intent(), INTENT);
        assert!(!event.label().is_empty());
    }
}

#[test]
fn a_fill_identifier_is_unique_across_phase_attempt_leg_and_level() {
    let mut seen = std::collections::BTreeSet::new();
    for phase in [BoxPhase::Entry, BoxPhase::Exit] {
        for attempt in 0..3 {
            for leg in 0..4 {
                for level in 0..5 {
                    assert!(
                        seen.insert(fill_id(INTENT, phase, attempt, leg, level)),
                        "a fill identifier repeated"
                    );
                }
            }
        }
    }
    assert_eq!(seen.len(), 120);
}

fn core_sources(root: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    let listing = std::fs::read_dir(root).expect("the execution tree is readable");
    for entry in listing {
        let path = entry.expect("the directory entry is readable").path();
        if path.is_dir() {
            core_sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn the_execution_core_carries_no_broker_client() {
    let mut sources = Vec::new();
    core_sources(std::path::Path::new(CORE_ROOT), &mut sources);
    assert!(
        sources.len() >= 18,
        "the sweep found only {} files under {CORE_ROOT}; a hardcoded list is how this guard \
         silently stops covering new code",
        sources.len()
    );

    for path in sources {
        let source = std::fs::read_to_string(&path).expect("the source file is readable");
        for marker in NETWORK_MARKERS {
            assert!(
                !source.contains(marker),
                "{} mentions {marker}; paper execution must not reach a broker",
                path.display()
            );
        }
    }
}

const EXIT_INTENT_BEFORE_ORDER_TYPE: &str = r#"{
  "v": 1,
  "seq": 12,
  "at_ms": 1758600000000,
  "event": {
    "exit_intent": {
      "intent": "2026-09-23-000001",
      "attempt": 1,
      "reason": "edge_converged",
      "legs": [
        {"role":"lower_call","side":"sell","security_id":70001,"limit_units":35200000,"quantity_units":100,"reference_turnover_units":3520000000},
        {"role":"upper_call","side":"buy","security_id":70002,"limit_units":10000000,"quantity_units":100,"reference_turnover_units":1000000000},
        {"role":"upper_put","side":"sell","security_id":70003,"limit_units":35200000,"quantity_units":100,"reference_turnover_units":3520000000},
        {"role":"lower_put","side":"buy","security_id":70004,"limit_units":10800000,"quantity_units":100,"reference_turnover_units":1080000000}
      ],
      "closing_credit_units": 4960000000,
      "exit_charge_estimate_units": 20000000,
      "net_pnl_units": 0,
      "realisable_net_units": 0
    }
  }
}"#;

#[test]
fn an_exit_written_before_order_type_existed_replays_as_the_limit_it_was() {
    let decoded: Record =
        serde_json::from_str(EXIT_INTENT_BEFORE_ORDER_TYPE).expect("an older exit still decodes");
    let Event::ExitIntent(exit) = decoded.event else {
        panic!("the fixture is an exit intent");
    };
    assert_eq!(exit.order_type, crate::control::profiles::OrderType::Limit);
    assert_eq!(exit.attempt, 1);
    assert_eq!(exit.closing_credit_units, 4_960_000_000);
}

#[test]
fn a_drain_exit_records_the_limit_it_was_dispatched_as() {
    let original = record(
        13,
        Event::ExitIntent(crate::box_arbitrage::execution::plan::exit_intent(
            INTENT.to_owned(),
            1,
            crate::common::money::Quantity::from_units(100).expect("a positive quantity"),
            &drain_order(),
        )),
    );
    let encoded = serde_json::to_string(&original).expect("the record encodes");
    assert!(
        encoded.contains("\"order_type\":\"limit\""),
        "ORD-1: a drain says on disk that it went at a limit: {encoded}"
    );
    let decoded: Record = serde_json::from_str(&encoded).expect("the record decodes");
    assert_eq!(decoded, original);

    let earlier = encoded.replace("\"order_type\":\"limit\"", "\"order_type\":\"market\"");
    let replayed: Record = serde_json::from_str(&earlier)
        .expect("a MARKET drain journalled before ORD-1 still decodes");
    assert!(matches!(
        replayed.event,
        Event::ExitIntent(ref exit)
            if exit.order_type == crate::control::profiles::OrderType::Market
    ));
}

fn drain_order() -> crate::box_arbitrage::execution::orders::ExitOrder {
    use crate::common::money::{Money, Price};
    crate::box_arbitrage::execution::orders::ExitOrder {
        intent: std::sync::Arc::from(INTENT),
        reason: crate::box_arbitrage::strategy::box_math::ExitReason::Drain,
        closing: std::array::from_fn(|at| crate::box_arbitrage::strategy::box_math::ClosingLeg {
            side: if at % 2 == 0 {
                crate::common::depth::Side::Sell
            } else {
                crate::common::depth::Side::Buy
            },
            turnover: Money::from_rupees(1_000),
            limit_price: Price::from_units(35_200_000).expect("a fixture price"),
            charges: Money::from_rupees(20),
        }),
        security_ids: [70_001, 70_002, 70_003, 70_004],
        quotes: [crate::dhan::feed_packets::Depth::default(); 4],
        closing_credit: Money::from_rupees(49_600),
        exit_charge_estimate: Money::from_rupees(200),
        net_pnl: Money::from_rupees(0),
        realisable_net: Money::from_rupees(0),
        card: crate::common::fees::DHAN_NSE_OPTIONS,
        order_type: crate::box_arbitrage::execution::plan::exit_order_type(OrderType::Limit),
        aggressive_limit_ticks: 0,
        basis: crate::box_arbitrage::strategy::fixtures::exit_basis(),
    }
}

#[test]
fn an_entry_written_before_the_gap_and_the_chain_kind_replays_as_it_ran() {
    let written = Record {
        v: 1,
        seq: 1,
        at_ms: 1_758_600_000_000,
        event: Event::EntryIntent(Box::new(crate::box_arbitrage::execution::support::entry(
            45_000,
        ))),
    };
    let mut encoded: serde_json::Value = serde_json::to_value(&written).expect("encodes");
    let intent = encoded["event"]["entry_intent"]
        .as_object_mut()
        .expect("the entry intent is an object");
    intent.remove("leg_gap_ms");
    intent.remove("stock_option");

    let decoded: Record = serde_json::from_value(encoded).expect("an older entry still decodes");
    let Event::EntryIntent(entry) = decoded.event else {
        panic!("the fixture is an entry intent");
    };
    assert_eq!(entry.leg_gap_ms, 0, "it was sent with no gap");
    assert!(
        !entry.stock_option,
        "before the field existed every drain went to market, so it reads the way it ran"
    );
}
