mod feed_node;
mod nodes;
mod stages;

use serde::Serialize;

use self::feed_node::feed;
use self::nodes::{
    broker, collector, database, executioner, margin_sense, selector, session, telegram, watcher,
};
use self::stages::{depth, order_updates, pre_trade, stage_two};
use super::Snapshot;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NodeState {
    Waiting,
    Ready,
    Active,
    Blocked,
    Degraded,
    Recovering,
    Halted,
    NotBuilt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Node {
    Feed,
    Depth,
    OrderUpdates,
    Selector,
    MarginSense,
    Watcher,
    StageTwo,
    PreTrade,
    Executioner,
    Broker,
    Collector,
    Database,
    Telegram,
    Session,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct NodeView {
    pub(crate) node: Node,
    pub(crate) label: &'static str,
    pub(crate) state: NodeState,
    pub(crate) reason: String,
    pub(crate) facts: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EdgeView {
    pub(crate) from: Node,
    pub(crate) to: Node,
    pub(crate) carries: &'static str,
    pub(crate) count: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct RuntimeView {
    pub(crate) mode: &'static str,
    pub(crate) nodes: Vec<NodeView>,
    pub(crate) edges: Vec<EdgeView>,
}

pub(super) fn node(
    node: Node,
    label: &'static str,
    state: NodeState,
    reason: impl Into<String>,
    facts: Vec<(&'static str, String)>,
) -> NodeView {
    NodeView {
        node,
        label,
        state,
        reason: reason.into(),
        facts,
    }
}

pub(crate) fn trading_mode(snapshot: &Snapshot) -> &'static str {
    let running = matches!(snapshot.watcher.run_state, "running" | "draining");
    if !running || snapshot.settings.kill_switch || snapshot.execution.mode.is_empty() {
        return "idle";
    }
    snapshot.execution.mode
}

pub(crate) fn of(snapshot: &Snapshot, now_ms: i64) -> RuntimeView {
    RuntimeView {
        mode: trading_mode(snapshot),
        nodes: vec![
            session(snapshot),
            feed(snapshot, now_ms),
            depth(snapshot),
            order_updates(snapshot),
            selector(snapshot),
            margin_sense(snapshot),
            watcher(snapshot),
            stage_two(snapshot),
            pre_trade(snapshot),
            executioner(snapshot),
            broker(snapshot),
            collector(snapshot),
            database(snapshot),
            telegram(snapshot),
        ],
        edges: edges(snapshot),
    }
}

fn edges(snapshot: &Snapshot) -> Vec<EdgeView> {
    let execution = &snapshot.execution;
    let commands = execution.entries_accepted
        + execution.entries_refused_duplicate
        + execution.entries_refused_draining
        + execution.exits_accepted
        + execution.exits_refused_unknown
        + execution.unwinds_accepted
        + execution.unwinds_refused_unknown
        + execution.commands_refused_stopped;
    let outcomes = execution.entries_established
        + execution.entries_aborted
        + execution.entries_missed
        + execution.exits_settled
        + execution.unwinds_flattened;
    let edge = |from, to, carries, count| EdgeView {
        from,
        to,
        carries,
        count,
    };
    vec![
        edge(
            Node::Feed,
            Node::Selector,
            "frames",
            Some(snapshot.feed.frames),
        ),
        edge(
            Node::Feed,
            Node::Watcher,
            "5-level books",
            Some(snapshot.feed.frames),
        ),
        edge(
            Node::Selector,
            Node::MarginSense,
            "strike windows",
            Some(snapshot.evaluation.selector_rebuilds),
        ),
        edge(
            Node::MarginSense,
            Node::Watcher,
            "affordable widths",
            Some(snapshot.watcher.evaluations),
        ),
        edge(
            Node::Watcher,
            Node::Depth,
            "watchlist",
            Some(snapshot.feed.depth.wanted as u64),
        ),
        edge(
            Node::Depth,
            Node::StageTwo,
            "20-level books",
            Some(snapshot.feed.depth.frames),
        ),
        edge(
            Node::Watcher,
            Node::StageTwo,
            "passes",
            Some(snapshot.watcher.deep_passed as u64),
        ),
        edge(
            Node::StageTwo,
            Node::PreTrade,
            "proposals and exits",
            Some(commands),
        ),
        edge(
            Node::PreTrade,
            Node::Executioner,
            "confirmed",
            Some(execution.entries_accepted + execution.exits_accepted),
        ),
        edge(
            Node::PreTrade,
            Node::Watcher,
            "refutations",
            Some(execution.entries_refused_quote + execution.exits_refused_quote),
        ),
        edge(
            Node::OrderUpdates,
            Node::Executioner,
            "broker updates",
            Some(execution.broker_updates),
        ),
        edge(Node::Executioner, Node::Watcher, "outcomes", Some(outcomes)),
        edge(
            Node::Executioner,
            Node::Depth,
            "open legs",
            Some(execution.open_boxes as u64 * 4),
        ),
        edge(Node::Executioner, Node::Broker, "orders", None),
        edge(
            Node::Executioner,
            Node::Collector,
            "journal",
            Some(snapshot.collector.journal_records as u64),
        ),
        edge(
            Node::Collector,
            Node::Database,
            "projections",
            Some(snapshot.collector.rows_written),
        ),
        edge(
            Node::Collector,
            Node::Telegram,
            "notices",
            Some(snapshot.collector.notices_sent),
        ),
    ]
}

#[cfg(test)]
#[path = "../../../../tests/server/state/runtime.rs"]
mod tests;
