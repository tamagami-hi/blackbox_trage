use super::*;
use crate::execution::support::{INTENT, entry, record};

const CORE_ROOT: &str = "src/execution";

const NETWORK_MARKERS: [&str; 5] = [
    "reqwest",
    "access_token",
    "margincalculator",
    "http",
    "Client",
];

#[test]
fn the_record_envelope_round_trips_with_its_money_intact() {
    let original = record(4, Event::EntryIntent(entry(45_000)));
    let encoded = serde_json::to_string(&original).expect("the record encodes");
    let decoded: Record = serde_json::from_str(&encoded).expect("the record decodes");
    assert_eq!(decoded, original);
    assert!(encoded.contains("\"entry_intent\""));
    assert!(encoded.contains("\"margin_units\":4500000000"));
}

#[test]
fn every_event_reports_the_intent_it_belongs_to() {
    let events = [
        Event::EntryIntent(entry(45_000)),
        Event::Dispatched(Dispatched {
            intent: INTENT.to_owned(),
            phase: BoxPhase::Entry,
            leg: 0,
            correlation: "c".to_owned(),
        }),
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: crate::strategy::box_math::ExitReason::ProfitCapture,
            exit_credit_units: 1,
            charges_incurred_units: 1,
            realised_net_units: 1,
        }),
        Event::Intervention(Intervention {
            intent: INTENT.to_owned(),
            detail: "d".to_owned(),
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
