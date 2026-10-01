use super::super::Snapshot;
use super::{Node, NodeState, NodeView, node};
use crate::box_arbitrage::execution::records::Mode;
use crate::dhan::sockets::Socket;

pub(super) fn order_updates(snapshot: &Snapshot) -> NodeView {
    let label = Socket::OrderUpdate.label();
    let standing = snapshot
        .feed
        .sockets
        .rows
        .iter()
        .find(|row| row.socket == label)
        .map_or("free", |row| row.standing);
    let execution = &snapshot.execution;
    let facts = vec![
        ("socket", standing.to_owned()),
        ("updates today", execution.broker_updates.to_string()),
        ("unmatched", execution.broker_updates_unmatched.to_string()),
    ];
    let live = execution.mode == Mode::Live.label();
    let (state, reason) = if !live {
        (
            NodeState::Waiting,
            "not in use in paper: no order reaches Dhan".to_owned(),
        )
    } else if standing == "open" {
        (
            NodeState::Active,
            "broker updates reach the executioner directly (PRE-5)".to_owned(),
        )
    } else {
        (
            NodeState::Degraded,
            format!("live, and the order update socket is {standing}"),
        )
    };
    node(Node::OrderUpdates, "Order updates", state, reason, facts)
}

pub(super) fn pre_trade(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.execution;
    let refused = view.entries_refused_quote + view.exits_refused_quote;
    let unquoted = view.entries_unquoted + view.exits_unquoted;
    let quote_calls = snapshot.metrics.as_ref().and_then(|metrics| {
        metrics
            .limits
            .categories
            .iter()
            .find(|category| category.category == "quote")
    });
    let facts = vec![
        (
            "quotes today",
            quote_calls.map_or_else(
                || "not reported".to_owned(),
                |calls| calls.granted_today.to_string(),
            ),
        ),
        ("refused at the quote", refused.to_string()),
        ("unquoted", unquoted.to_string()),
        (
            "margin unmeasured",
            view.entries_margin_unmeasured.to_string(),
        ),
        (
            "over the exact margin",
            view.entries_refused_exact_margin.to_string(),
        ),
    ];
    let (state, reason) = if snapshot.settings.kill_switch && view.live.open == 0 {
        (NodeState::Halted, "the kill switch is engaged".to_owned())
    } else if !snapshot.watcher.configured || snapshot.watcher.run_state == "stopped" {
        (NodeState::Waiting, "it starts with the watcher".to_owned())
    } else if unquoted > 0 || view.entries_margin_unmeasured > 0 {
        (
            NodeState::Degraded,
            format!(
                "{unquoted} commands went unquoted and {} margins unmeasured today",
                view.entries_margin_unmeasured
            ),
        )
    } else {
        (
            NodeState::Ready,
            "Dhan's quote rechecks every entry's gate and every exit; an entry also needs its \
             exact margin, and open boxes ride the same poll for their marks"
                .to_owned(),
        )
    };
    node(Node::PreTrade, "Quote + margin", state, reason, facts)
}
