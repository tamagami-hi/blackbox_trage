use super::*;

use crate::control::fixtures::sane;
use crate::server::state::{now_millis, snapshot::Snapshot};

fn running() -> (Snapshot, i64) {
    let now = now_millis();
    let mut snapshot = Snapshot::new(now);
    snapshot.profiles.save("routing", sane(), now).unwrap();
    snapshot.profiles.apply("routing", 1, None, now).unwrap();
    snapshot.watcher.configured = true;
    snapshot.watcher.run_state = "running";
    snapshot.execution.mode = "paper";
    snapshot.execution.recovered = true;
    (snapshot, now)
}

fn edge(view: &RuntimeView, from: Node, to: Node) -> &EdgeView {
    view.edges
        .iter()
        .find(|edge| edge.from == from && edge.to == to)
        .unwrap_or_else(|| panic!("{from:?} to {to:?} must be published"))
}

#[test]
fn stage_one_sends_entries_and_exits_straight_to_dhans_quote() {
    let (mut snapshot, now) = running();
    snapshot.execution.entries_accepted = 3;
    snapshot.execution.exits_accepted = 2;
    snapshot.execution.unwinds_accepted = 1;
    let view = of(&snapshot, now);

    let checks = edge(&view, Node::Watcher, Node::PreTrade);
    assert!(checks.enabled);
    assert_eq!(checks.count, Some(6));
    assert_eq!(
        edge(&view, Node::PreTrade, Node::Executioner).count,
        Some(6)
    );
    assert!(edge(&view, Node::PreTrade, Node::Watcher).enabled);
    assert!(
        view.nodes
            .iter()
            .all(|card| !card.label.contains("20") && !card.label.contains("Stage 2")),
        "nothing on the flow belongs to the retired 20-level stage"
    );
}

#[test]
fn a_stopped_engine_draws_its_routes_but_runs_none_of_them() {
    let (mut snapshot, now) = running();
    snapshot.watcher.run_state = "stopped";
    let view = of(&snapshot, now);

    for (from, to) in [
        (Node::Feed, Node::Watcher),
        (Node::Watcher, Node::PreTrade),
        (Node::PreTrade, Node::Executioner),
    ] {
        assert!(!edge(&view, from, to).enabled, "{from:?} to {to:?}");
    }
    assert!(
        edge(&view, Node::Executioner, Node::Collector).enabled,
        "the journal is always written"
    );
}

#[test]
fn a_draining_engine_still_sends_exits_to_the_quote() {
    let (mut snapshot, now) = running();
    snapshot.watcher.run_state = "draining";
    assert!(edge(&of(&snapshot, now), Node::Watcher, Node::PreTrade).enabled);
}

#[test]
fn the_paper_broker_lane_is_closed_and_live_opens_it() {
    let (mut snapshot, now) = running();
    assert!(!edge(&of(&snapshot, now), Node::Executioner, Node::Broker).enabled);

    snapshot.settings.live_trading = true;
    assert!(
        !edge(&of(&snapshot, now), Node::Executioner, Node::Broker).enabled,
        "Live Trading alone opens no lane while box arbitrage's mode is paper"
    );
    snapshot.settings.algorithms.box_arbitrage.mode =
        crate::box_arbitrage::execution::records::Mode::Live;
    assert!(edge(&of(&snapshot, now), Node::Executioner, Node::Broker).enabled);
}
