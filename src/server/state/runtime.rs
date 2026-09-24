use serde::Serialize;

use super::views::Phase;
use super::{FEED_SILENCE_LIMIT_MS, Snapshot, environment};
use crate::market::session::MarketState;
use crate::storage::db::Health;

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
    Selector,
    MarginSense,
    Watcher,
    Executioner,
    Broker,
    Collector,
    Database,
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

fn node(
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

pub(crate) fn of(snapshot: &Snapshot, now_ms: i64) -> RuntimeView {
    RuntimeView {
        mode: snapshot.execution.mode,
        nodes: vec![
            feed(snapshot, now_ms),
            selector(snapshot),
            margin_sense(snapshot),
            watcher(snapshot),
            executioner(snapshot),
            broker(snapshot),
            collector(),
            database(snapshot),
            session(snapshot),
        ],
        edges: edges(snapshot),
    }
}

fn reported(value: &str) -> String {
    if value.is_empty() {
        "not reported".to_owned()
    } else {
        value.to_owned()
    }
}

fn feed(snapshot: &Snapshot, now_ms: i64) -> NodeView {
    let view = &snapshot.feed;
    let facts = vec![
        ("frames", view.frames.to_string()),
        ("generation", view.market_data.generation.to_string()),
        (
            "updates last second",
            view.market_data.updates_last_second.to_string(),
        ),
        ("books missing", view.market_data.books.missing.to_string()),
    ];
    let (state, reason) = if snapshot.settings.kill_switch {
        (NodeState::Halted, "the kill switch is engaged".to_owned())
    } else if snapshot.phase == Phase::Halted {
        (NodeState::Halted, snapshot.detail.clone())
    } else if view.connected {
        match snapshot.feed_age_ms(now_ms) {
            Some(age) if age <= FEED_SILENCE_LIMIT_MS => {
                (NodeState::Active, "frames are arriving".to_owned())
            }
            Some(age) => (
                NodeState::Degraded,
                format!("connected, but no frame for {} s", age / 1_000),
            ),
            None => (NodeState::Waiting, "connected, no frame yet".to_owned()),
        }
    } else if snapshot.phase == Phase::FeedDisconnected {
        (
            NodeState::Recovering,
            "the feed dropped and is reconnecting".to_owned(),
        )
    } else if matches!(snapshot.phase, Phase::AuthFailed | Phase::InstrumentsFailed) {
        (NodeState::Blocked, snapshot.detail.clone())
    } else {
        (NodeState::Waiting, snapshot.phase.label().to_owned())
    };
    node(Node::Feed, "Feed", state, reason, facts)
}

fn selector(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.evaluation;
    let facts = vec![
        ("eligible", view.eligible_underlyings.to_string()),
        ("band", reported(view.band)),
        ("pairs", view.pairs.to_string()),
        ("recentres", view.recentres.to_string()),
    ];
    let (state, reason) = if snapshot.catalog.is_none() {
        (
            NodeState::Waiting,
            "no instrument universe is loaded".to_owned(),
        )
    } else if view.eligible_underlyings == 0 {
        (
            NodeState::Waiting,
            "no underlying has a complete scan window yet".to_owned(),
        )
    } else if view.incomplete_windows > 0 {
        (
            NodeState::Degraded,
            format!(
                "{} underlyings have an incomplete window",
                view.incomplete_windows
            ),
        )
    } else {
        (NodeState::Active, "every window is complete".to_owned())
    };
    node(Node::Selector, "Selector", state, reason, facts)
}

fn margin_sense(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.watcher;
    let facts = vec![
        ("budget", reported(&view.effective_budget)),
        (
            "committed",
            view.committed_margin
                .clone()
                .unwrap_or_else(|| "nothing held".to_owned()),
        ),
        ("margin unknown", view.margin_unknown.to_string()),
        (
            "insufficient headroom",
            view.insufficient_headroom.to_string(),
        ),
    ];
    let (state, reason) = if !view.configured {
        (
            NodeState::Waiting,
            "the watcher has not reported a pass".to_owned(),
        )
    } else if view.authoritative_budget.is_none() {
        (
            NodeState::Blocked,
            "there is no authoritative budget".to_owned(),
        )
    } else if view.insufficient_headroom > 0 {
        (
            NodeState::Blocked,
            "committed margin leaves no headroom for another box".to_owned(),
        )
    } else if view.margin_unknown > 0 {
        (
            NodeState::Degraded,
            "some candidates have no margin estimate, which blocks rather than counts as zero"
                .to_owned(),
        )
    } else {
        (NodeState::Ready, "headroom is available".to_owned())
    };
    node(Node::MarginSense, "Margin Sense", state, reason, facts)
}

fn watcher(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.watcher;
    let facts = vec![
        ("passes", view.evaluations.to_string()),
        (
            "depth qualified",
            format!("{} of {}", view.depth_qualified, view.depth_evaluated),
        ),
        (
            "touch qualified",
            format!("{} of {}", view.touch_qualified, view.touch_evaluated),
        ),
        ("heartbeat", format!("{} ms", view.heartbeat_ms)),
        ("snapshot", view.last_sequence.to_string()),
        ("last scan", format!("{} µs", view.last_scan_us)),
    ];
    let detail = view.run_state_detail.unwrap_or_default();
    let (state, reason) = if snapshot.settings.kill_switch {
        (NodeState::Halted, "the kill switch is engaged".to_owned())
    } else if !view.configured {
        (
            NodeState::Waiting,
            view.unconfigured_reason
                .clone()
                .unwrap_or_else(|| "it starts with the market feed".to_owned()),
        )
    } else if view.run_state == "draining" {
        (NodeState::Blocked, detail.to_owned())
    } else if view.run_state == "stopped" {
        (NodeState::Waiting, detail.to_owned())
    } else if let Some(stopped) = view.entries_stopped_reason {
        (NodeState::Blocked, stopped.to_owned())
    } else {
        (NodeState::Active, "evaluating every snapshot".to_owned())
    };
    node(Node::Watcher, "Watcher", state, reason, facts)
}

fn executioner(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.execution;
    let facts = vec![
        ("open", view.open_boxes.to_string()),
        ("mode", view.mode.to_owned()),
        ("unresolved", view.unresolved_boxes.to_string()),
        ("awaiting unwind", view.awaiting_unwind.to_string()),
        ("journal records", view.journal_records.to_string()),
    ];
    let (state, reason) = if let Some(failed) = &view.recovery_failed {
        (
            NodeState::Halted,
            format!("the journal will not replay: {failed}"),
        )
    } else if !view.recovered {
        (
            NodeState::Waiting,
            "the day's journal has not been replayed yet".to_owned(),
        )
    } else if view.unresolved_boxes > 0 {
        (
            NodeState::Recovering,
            format!("{} boxes carry unresolved exposure", view.unresolved_boxes),
        )
    } else if view.awaiting_unwind > 0 {
        (
            NodeState::Blocked,
            format!(
                "{} boxes hold residual legs awaiting an unwind",
                view.awaiting_unwind
            ),
        )
    } else if view.open_boxes > 0 {
        (
            NodeState::Active,
            format!("{} boxes are open", view.open_boxes),
        )
    } else {
        (
            NodeState::Ready,
            "flat, and ready for a proposal".to_owned(),
        )
    };
    node(Node::Executioner, "Executioner", state, reason, facts)
}

fn broker(snapshot: &Snapshot) -> NodeView {
    let market = snapshot
        .market
        .as_ref()
        .map_or(MarketState::Reset, |view| view.state);
    if !environment(market).live_execution_built {
        return node(
            Node::Broker,
            "Dhan Broker",
            NodeState::NotBuilt,
            "only paper execution is built, so no order reaches Dhan",
            vec![("orders sent", "none".to_owned())],
        );
    }
    node(
        Node::Broker,
        "Dhan Broker",
        NodeState::Ready,
        "live placement is built",
        Vec::new(),
    )
}

fn collector() -> NodeView {
    node(
        Node::Collector,
        "Collector",
        NodeState::NotBuilt,
        "outcomes are journaled and readable on the telemetry page, but nothing projects them \
         to PostgreSQL or Telegram yet",
        Vec::new(),
    )
}

fn database(snapshot: &Snapshot) -> NodeView {
    let health = snapshot.storage.database;
    let facts = vec![("health", health.label().to_owned())];
    let (state, reason) = match health {
        Health::Disabled => (NodeState::Blocked, "no database is configured"),
        Health::Unreachable => (NodeState::Degraded, "the database is unreachable"),
        Health::Ready => (NodeState::Ready, "connected"),
    };
    node(Node::Database, "PostgreSQL", state, reason, facts)
}

fn session(snapshot: &Snapshot) -> NodeView {
    let exposed = snapshot.execution.open_boxes + snapshot.execution.unresolved_boxes;
    let Some(market) = snapshot.market.as_ref() else {
        return node(Node::Session, "Session", NodeState::Waiting, "", Vec::new());
    };
    let facts = vec![
        ("market", market.state_label.to_owned()),
        ("feed closes", market.feed_closes_at.to_owned()),
        ("reset", market.resets_at.to_owned()),
        ("next session in", market.until_next_session.clone()),
        ("open exposure", exposed.to_string()),
    ];
    let (state, reason) = if snapshot.settings.kill_switch {
        (NodeState::Halted, "the kill switch is engaged".to_owned())
    } else if market.state == MarketState::Open {
        (NodeState::Active, "the market is open".to_owned())
    } else if exposed > 0 {
        (
            NodeState::Degraded,
            format!("{exposed} boxes are open outside the session"),
        )
    } else {
        (NodeState::Waiting, market.state_label.to_owned())
    };
    node(Node::Session, "Session", state, reason, facts)
}

fn edges(snapshot: &Snapshot) -> Vec<EdgeView> {
    let execution = &snapshot.execution;
    let commands = execution.entries_accepted
        + execution.entries_refused_duplicate
        + execution.entries_refused_draining
        + execution.exits_accepted
        + execution.exits_refused_unknown
        + execution.commands_refused_stopped
        + execution.commands_refused_live_off;
    let outcomes = execution.entries_established
        + execution.entries_aborted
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
            Node::Selector,
            Node::Watcher,
            "snapshots",
            Some(snapshot.evaluation.captures),
        ),
        edge(Node::MarginSense, Node::Watcher, "headroom", None),
        edge(
            Node::Watcher,
            Node::Selector,
            "recentre",
            Some(snapshot.evaluation.recentres),
        ),
        edge(
            Node::Watcher,
            Node::Executioner,
            "proposals and exits",
            Some(commands),
        ),
        edge(Node::Executioner, Node::Watcher, "outcomes", Some(outcomes)),
        edge(Node::Executioner, Node::Broker, "orders", None),
        edge(Node::Executioner, Node::Collector, "journal", None),
        edge(Node::Collector, Node::Database, "projections", None),
    ]
}

#[cfg(test)]
#[path = "../../../tests/server/state/runtime.rs"]
mod tests;
