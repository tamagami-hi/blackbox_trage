mod feed_node;
mod nodes;
mod routes;
mod stages;

use serde::Serialize;

use self::feed_node::feed;
use self::nodes::{
    broker, collector, database, executioner, margin_sense, selector, session, telegram, watcher,
};
use self::routes::edges;
use self::stages::{depth, order_updates, pre_trade, stage_two};
use super::Snapshot;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NodeState {
    Bypassed,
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
    pub(crate) enabled: bool,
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

#[cfg(test)]
#[path = "../../../../tests/server/state/runtime.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/server/state/runtime_routes.rs"]
mod route_tests;
