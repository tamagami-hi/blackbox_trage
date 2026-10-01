use super::*;

use crate::market::calendar::Holidays;
use crate::market::session::MarketState;
use crate::pipeline::Status;
use crate::server::state::views::CatalogView;
use crate::server::state::{FEED_SILENCE_LIMIT_MS, now_millis};

fn derived() -> (Snapshot, i64) {
    let now = now_millis();
    let mut snapshot = Snapshot::new(now);
    snapshot.derive(
        now,
        &Holidays::default(),
        crate::metrics::latency::Latency::default().view(),
        0,
    );
    (snapshot, now)
}

fn state_of(view: &RuntimeView, wanted: Node) -> NodeState {
    view.nodes
        .iter()
        .find(|entry| entry.node == wanted)
        .map(|entry| entry.state)
        .expect("every node is published")
}

#[test]
fn the_broker_node_follows_the_live_switch_and_paper_draws_no_order_counter() {
    let (mut snapshot, now) = derived();
    let view = of(&snapshot, now);

    assert_eq!(
        state_of(&view, Node::Broker),
        NodeState::Ready,
        "live is built; with the switch off the broker only waits"
    );
    assert_eq!(state_of(&view, Node::Collector), NodeState::Waiting);
    let orders = view
        .edges
        .iter()
        .find(|edge| edge.to == Node::Broker)
        .expect("the broker edge is drawn");
    assert_eq!(
        orders.count, None,
        "paper must not carry a counter the console could animate on the broker path"
    );

    snapshot.settings.live_trading = true;
    assert_eq!(
        state_of(&of(&snapshot, now), Node::Broker),
        NodeState::Active
    );
}

#[test]
fn a_connected_feed_that_has_gone_silent_is_degraded_not_active() {
    let (mut snapshot, now) = derived();
    snapshot.feed.connected = true;
    snapshot.feed.last_frame_at_ms = Some(now - FEED_SILENCE_LIMIT_MS as i64 - 1_000);

    assert_eq!(
        state_of(&of(&snapshot, now), Node::Feed),
        NodeState::Degraded
    );

    snapshot.feed.last_frame_at_ms = Some(now - 100);
    assert_eq!(state_of(&of(&snapshot, now), Node::Feed), NodeState::Active);
}

#[test]
fn the_kill_switch_halts_every_node_it_governs() {
    let (mut snapshot, now) = derived();
    snapshot.feed.connected = true;
    snapshot.feed.last_frame_at_ms = Some(now);
    snapshot.watcher.configured = true;
    snapshot.watcher.run_state = "running";
    snapshot.settings.kill_switch = true;

    let view = of(&snapshot, now);
    for halted in [Node::Feed, Node::Watcher, Node::Session] {
        assert_eq!(state_of(&view, halted), NodeState::Halted, "{halted:?}");
    }
}

#[test]
fn unresolved_exposure_outranks_an_open_book() {
    let (mut snapshot, now) = derived();
    snapshot.execution.recovered = true;
    snapshot.execution.open_boxes = 2;
    snapshot.execution.unresolved_boxes = 1;

    assert_eq!(
        state_of(&of(&snapshot, now), Node::Executioner),
        NodeState::Recovering
    );
}

#[test]
fn a_box_open_after_the_close_is_degraded_rather_than_waiting() {
    let (mut snapshot, now) = derived();
    if let Some(market) = snapshot.market.as_mut() {
        market.state = MarketState::PostClose;
    }
    snapshot.execution.open_boxes = 1;

    assert_eq!(
        state_of(&of(&snapshot, now), Node::Session),
        NodeState::Degraded
    );

    snapshot.execution.open_boxes = 0;
    assert_eq!(
        state_of(&of(&snapshot, now), Node::Session),
        NodeState::Waiting
    );
}

#[test]
fn an_edge_counts_what_crossed_it_not_what_the_last_pass_saw() {
    let (mut snapshot, now) = derived();
    snapshot.execution.entries_established = 3;
    snapshot.execution.entries_aborted = 1;
    snapshot.execution.exits_settled = 2;
    snapshot.execution.unwinds_flattened = 1;
    snapshot.watcher.proposals = 5;

    let view = of(&snapshot, now);
    let outcomes = view
        .edges
        .iter()
        .find(|edge| edge.from == Node::Executioner && edge.to == Node::Watcher)
        .expect("the acknowledgement path is drawn");
    assert_eq!(outcomes.count, Some(7));
}

#[test]
fn a_database_outage_is_a_backlog_and_not_a_loss() {
    let (mut snapshot, now) = derived();
    snapshot.collector.runs = 3;
    snapshot.collector.database_configured = true;
    snapshot.collector.journal_records = 40;
    snapshot.collector.projected_records = 25;
    snapshot.collector.projection_error = Some("Postgres did not answer".to_owned());

    let view = of(&snapshot, now);
    let collector = view
        .nodes
        .iter()
        .find(|entry| entry.node == Node::Collector)
        .expect("the collector is drawn");

    assert_eq!(collector.state, NodeState::Degraded);
    assert!(collector.reason.starts_with("15 records wait"));
}

fn edge_count(view: &RuntimeView, from: Node, to: Node) -> Option<u64> {
    view.edges
        .iter()
        .find(|edge| edge.from == from && edge.to == to)
        .expect("the edge is drawn")
        .count
}

#[test]
fn an_idle_collector_sweep_does_not_move_the_journal_edge() {
    let (mut snapshot, now) = derived();
    snapshot.collector.journal_records = 23;
    let before = edge_count(&of(&snapshot, now), Node::Executioner, Node::Collector);

    snapshot.collector.runs += 1;

    assert_eq!(
        edge_count(&of(&snapshot, now), Node::Executioner, Node::Collector),
        before,
        "the collector sweeps every 30 s whether or not anything was written, and a sweep \
         that read nothing new is not journal traffic"
    );

    snapshot.collector.journal_records += 4;
    assert!(edge_count(&of(&snapshot, now), Node::Executioner, Node::Collector) > before);
}

#[test]
fn an_unwind_the_watcher_sends_moves_the_command_edge() {
    let (mut snapshot, now) = derived();
    let before = edge_count(&of(&snapshot, now), Node::StageTwo, Node::PreTrade);

    snapshot.execution.unwinds_accepted += 1;
    snapshot.execution.unwinds_refused_unknown += 1;

    assert_eq!(
        edge_count(&of(&snapshot, now), Node::StageTwo, Node::PreTrade),
        before.map(|count| count + 2),
        "an unwind crosses the same channel as an entry or an exit"
    );
}

#[test]
fn the_trading_mode_reads_idle_unless_the_engine_is_working() {
    let (mut snapshot, _) = derived();
    snapshot.execution.mode = "paper";

    snapshot.watcher.run_state = "stopped";
    assert_eq!(
        trading_mode(&snapshot),
        "idle",
        "a stopped engine trades nothing"
    );

    snapshot.watcher.run_state = "running";
    assert_eq!(trading_mode(&snapshot), "paper");

    snapshot.watcher.run_state = "draining";
    assert_eq!(
        trading_mode(&snapshot),
        "paper",
        "a drain still works the book"
    );

    snapshot.settings.kill_switch = true;
    assert_eq!(trading_mode(&snapshot), "idle");

    snapshot.settings.kill_switch = false;
    snapshot.execution.mode = "";
    assert_eq!(
        trading_mode(&snapshot),
        "idle",
        "no executioner yet means nothing is trading"
    );
}

#[test]
fn the_trading_stage_follows_the_run_state_and_never_reads_not_built() {
    let (mut snapshot, _) = derived();
    snapshot.execution.mode = "paper";

    snapshot.watcher.run_state = "running";
    let (status, detail) = crate::server::state::snapshot::trading_stage(&snapshot);
    assert_eq!(
        (status, detail.as_str()),
        (Status::Running, "trading in paper")
    );

    snapshot.watcher.run_state = "stopped";
    snapshot.watcher.run_state_detail = Some("the engine is stopped");
    assert_eq!(
        crate::server::state::snapshot::trading_stage(&snapshot).0,
        Status::Idle
    );

    snapshot.settings.kill_switch = true;
    let (status, detail) = crate::server::state::snapshot::trading_stage(&snapshot);
    assert_eq!(status, Status::Blocked);
    assert!(!detail.contains("not built"), "{detail}");
}

#[test]
fn a_selector_that_never_started_names_why_instead_of_blaming_its_windows() {
    let (mut snapshot, now) = derived();
    snapshot.watcher.configured = false;
    snapshot.watcher.unconfigured_reason =
        Some("no profile revision is active, so no box is evaluated".to_owned());
    let view = of(&snapshot, now);
    let reason = |wanted: Node| {
        view.nodes
            .iter()
            .find(|entry| entry.node == wanted)
            .map(|entry| entry.reason.clone())
            .expect("every node is published")
    };

    assert_eq!(
        reason(Node::MarginSense),
        "not running: no profile revision is active, so no box is evaluated"
    );
    snapshot.catalog = Some(CatalogView {
        spot_instruments: 215,
        index_underlyings: 5,
        stock_underlyings: 210,
        spot_index: 5,
        spot_equity: 210,
        dropped: Vec::new(),
        strikes_per_side: 5,
        band_ladders: 215,
        band_legs: 4_730,
        band_subscribed: 4_730,
        planned_total: 4_945,
        planned_messages: 51,
        planned_connections: 1,
        planned_spare: 55,
        per_connection: 5_000,
        max_connections: 5,
    });
    let view = of(&snapshot, now);
    let selector = view
        .nodes
        .iter()
        .find(|entry| entry.node == Node::Selector)
        .expect("every node is published");
    assert_eq!(
        (selector.state, selector.reason.as_str()),
        (
            NodeState::Waiting,
            "not running: no profile revision is active, so no box is evaluated"
        ),
        "a selector the watcher never started must not read as short of scan windows"
    );
}

fn fact(view: &RuntimeView, node: Node, label: &str) -> String {
    view.nodes
        .iter()
        .find(|entry| entry.node == node)
        .and_then(|card| card.facts.iter().find(|(named, _)| *named == label))
        .map(|(_, value)| value.clone())
        .unwrap_or_else(|| panic!("the {node:?} card has no {label} fact"))
}

#[test]
fn the_main_feed_card_carries_only_the_main_feed_in_short_values() {
    let (mut snapshot, now) = derived();
    snapshot.feed.disconnects = 2;
    snapshot.feed.last_recovery_ms = Some(830);
    let view = of(&snapshot, now);
    let card = view
        .nodes
        .iter()
        .find(|entry| entry.node == Node::Feed)
        .expect("the main feed is drawn");

    assert_eq!(card.facts.len(), 5, "no more than five figures on a card");
    assert!(
        card.facts
            .iter()
            .all(|(label, _)| !label.contains("20-level")),
        "the 20-level figures live on the depth node and on stage 2's controls"
    );
    assert_eq!(fact(&view, Node::Feed, "disconnects"), "2");
    assert_eq!(fact(&view, Node::Feed, "last recovery"), "830 ms");
    assert_eq!(fact(&view, Node::Feed, "frame age"), "—");
}

#[test]
fn the_depth_card_gives_its_first_book_and_reconnects() {
    let (mut snapshot, now) = derived();
    assert_eq!(
        fact(&of(&snapshot, now), Node::Depth, "first book"),
        "none yet"
    );

    snapshot.feed.depth.latency.first_book = crate::metrics::latency::Spread {
        p50: Some(128_000),
        worst: Some(203_000),
        ..crate::metrics::latency::Spread::default()
    };
    snapshot.feed.depth.connections[0].connects = 3;
    let view = of(&snapshot, now);
    assert_eq!(
        fact(&view, Node::Depth, "first book"),
        "128 ms · worst 203 ms"
    );
    assert_eq!(fact(&view, Node::Depth, "reconnects"), "2");
}

#[test]
fn the_flow_draws_fourteen_nodes_in_three_lanes_with_every_edge_between_drawn_nodes() {
    let (snapshot, now) = derived();
    let view = of(&snapshot, now);

    assert_eq!(view.nodes.len(), 14);
    let drawn: Vec<Node> = view.nodes.iter().map(|entry| entry.node).collect();
    for edge in &view.edges {
        assert!(
            drawn.contains(&edge.from) && drawn.contains(&edge.to),
            "{:?} to {:?} joins nodes the flow draws",
            edge.from,
            edge.to
        );
    }
    for (from, to) in [
        (Node::Depth, Node::StageTwo),
        (Node::Watcher, Node::StageTwo),
        (Node::PreTrade, Node::Executioner),
        (Node::PreTrade, Node::Watcher),
        (Node::OrderUpdates, Node::Executioner),
        (Node::Executioner, Node::Depth),
    ] {
        assert!(
            view.edges
                .iter()
                .any(|edge| edge.from == from && edge.to == to),
            "{from:?} to {to:?} is drawn"
        );
    }
}

#[test]
fn stage_two_waits_while_twenty_level_confirmation_is_off() {
    let (snapshot, now) = derived();
    let view = of(&snapshot, now);
    let stage = view
        .nodes
        .iter()
        .find(|entry| entry.node == Node::StageTwo)
        .expect("stage 2 is drawn");
    assert_eq!(stage.state, NodeState::Waiting);
    assert!(stage.reason.contains("confirmation is off"));
}

#[test]
fn the_order_update_socket_is_not_in_use_in_paper() {
    let (mut snapshot, now) = derived();
    snapshot.execution.mode = "paper";
    assert_eq!(
        state_of(&of(&snapshot, now), Node::OrderUpdates),
        NodeState::Waiting
    );

    snapshot.execution.mode = "live";
    assert_eq!(
        state_of(&of(&snapshot, now), Node::OrderUpdates),
        NodeState::Degraded,
        "live with no open order socket is a fault, not a wait"
    );
}

#[test]
fn a_wanted_contract_with_no_depth_socket_degrades_the_depth_node() {
    let (mut snapshot, now) = derived();
    snapshot.feed.depth.ceiling = 3;
    snapshot.feed.depth.sockets = 2;
    snapshot.feed.depth.wanted = 60;
    snapshot.feed.depth.placed = 50;
    assert_eq!(
        state_of(&of(&snapshot, now), Node::Depth),
        NodeState::Degraded
    );

    snapshot.feed.depth.placed = 60;
    assert_eq!(
        state_of(&of(&snapshot, now), Node::Depth),
        NodeState::Active
    );
}

#[test]
fn an_unquoted_command_degrades_the_pre_trade_stage() {
    let (mut snapshot, now) = derived();
    snapshot.watcher.configured = true;
    assert_eq!(
        state_of(&of(&snapshot, now), Node::PreTrade),
        NodeState::Ready
    );

    snapshot.execution.entries_unquoted = 1;
    assert_eq!(
        state_of(&of(&snapshot, now), Node::PreTrade),
        NodeState::Degraded
    );
}

#[test]
fn no_card_carries_more_than_six_figures() {
    let (mut snapshot, now) = derived();
    snapshot.feed.connected = true;
    snapshot.watcher.configured = true;
    snapshot.execution.mode = "live";
    for card in of(&snapshot, now).nodes {
        assert!(
            card.facts.len() <= 6,
            "{} carries {} figures; detail belongs in its panel",
            card.label,
            card.facts.len()
        );
    }
}
