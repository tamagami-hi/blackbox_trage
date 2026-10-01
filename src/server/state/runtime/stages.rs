use super::super::Snapshot;
use super::super::depth::DepthFeedView;
use super::{Node, NodeState, NodeView, node};
use crate::box_arbitrage::execution::records::Mode;
use crate::dhan::sockets::Socket;

fn first_book(view: &DepthFeedView) -> String {
    match (view.latency.first_book.p50, view.latency.first_book.worst) {
        (Some(p50), Some(worst)) => format!("{} ms · worst {} ms", p50 / 1_000, worst / 1_000),
        _ => "none yet".to_owned(),
    }
}

fn reconnects(view: &DepthFeedView) -> u64 {
    view.connections
        .iter()
        .map(|connection| connection.connects.saturating_sub(1))
        .sum()
}

pub(super) fn depth(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.feed.depth;
    let sockets = if view.shed == 0 {
        format!("{} of {}", view.sockets, view.ceiling)
    } else {
        format!(
            "{} of {} · {} given up",
            view.sockets, view.ceiling, view.shed
        )
    };
    let facts = vec![
        ("sockets", sockets),
        (
            "contracts",
            format!("{} of {} placed", view.placed, view.wanted),
        ),
        ("updates a second", view.updates_last_second.to_string()),
        (
            "books",
            format!("{} live · {} waiting", view.books_live, view.books_waiting),
        ),
        ("first book", first_book(view)),
        ("reconnects", reconnects(view).to_string()),
    ];
    let quiet = view
        .connections
        .iter()
        .filter(|connection| connection.open && connection.quiet)
        .count();
    let feed_enabled = snapshot
        .profiles
        .active_profile()
        .is_none_or(|profile| profile.watcher.twenty_level_feed);
    let (state, reason) = if !feed_enabled {
        (
            NodeState::Bypassed,
            "20-level websocket is off; boxes are tracked on Dhan's quote poll".to_owned(),
        )
    } else if view.ceiling == 0 {
        (
            NodeState::Waiting,
            "no depth socket is allowed yet".to_owned(),
        )
    } else if view.sockets == 0 {
        (NodeState::Waiting, "no 20-level socket is open".to_owned())
    } else if view.placed < view.wanted {
        (
            NodeState::Degraded,
            format!(
                "{} wanted contracts have no socket",
                view.wanted - view.placed
            ),
        )
    } else if quiet > 0 {
        (
            NodeState::Degraded,
            format!("{quiet} open sockets have gone quiet"),
        )
    } else if view.wanted == 0 {
        (
            NodeState::Ready,
            "open, and no contract is wanted yet".to_owned(),
        )
    } else {
        (
            NodeState::Active,
            format!("{} contracts stream 20 levels", view.placed),
        )
    };
    node(Node::Depth, "20-level depth", state, reason, facts)
}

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

pub(super) fn stage_two(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.watcher;
    let profile = snapshot.profiles.active_profile();
    let confirming = profile
        .as_ref()
        .is_some_and(|profile| profile.watcher.twenty_level_confirmation);
    let deciding = profile
        .as_ref()
        .is_some_and(|profile| profile.watcher.twenty_level_decides);
    let facts = vec![
        ("passed", view.deep_passed.to_string()),
        ("awaiting depth", view.deep_awaiting.to_string()),
        ("short", view.deep_short.to_string()),
        (
            "promotions",
            format!(
                "{} promoted, {} waiting, {} refused",
                view.promotions_promoted, view.promotions_waiting, view.promotions_refused
            ),
        ),
    ];
    let (state, reason) = if snapshot.settings.kill_switch {
        (
            NodeState::Halted,
            "the kill switch stops entry checks".to_owned(),
        )
    } else if profile.is_none() {
        (NodeState::Waiting, "no profile is applied".to_owned())
    } else if profile.is_some_and(|profile| !profile.watcher.twenty_level_feed) {
        (NodeState::Bypassed, "20-level websocket is off: entries bypass stage 2; stage 1 and Dhan's quote decide entries and exits".to_owned())
    } else if !confirming {
        (
            NodeState::Bypassed,
            "20-level confirmation is off: entries bypass stage 2 and go from stage 1 to \
             Dhan's quote and the exact margin check; the depth sockets still run"
                .to_owned(),
        )
    } else if !view.configured || view.run_state == "stopped" {
        (
            NodeState::Waiting,
            "entry checks wait for the watcher to run".to_owned(),
        )
    } else if view.run_state == "draining" || view.entries_stopped || view.past_entries_stop {
        (
            NodeState::Blocked,
            "entries are stopped; exits and recovery bypass stage 2".to_owned(),
        )
    } else if view.deep_awaiting > 0 && view.deep_passed == 0 {
        (
            NodeState::Waiting,
            format!(
                "{} boxes wait for four live 20-level books",
                view.deep_awaiting
            ),
        )
    } else if deciding {
        (
            NodeState::Active,
            "the 20-level walk decides each listed box".to_owned(),
        )
    } else {
        (
            NodeState::Active,
            "the 20-level walk confirms stage 1's passes".to_owned(),
        )
    };
    node(Node::StageTwo, "Stage 2", state, reason, facts)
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
    let quoting = snapshot
        .profiles
        .active_profile()
        .is_none_or(|profile| profile.execution.quote_before_orders);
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
    } else if quoting {
        (
            NodeState::Ready,
            "Dhan's quote rechecks the entry gate and exit rules; every entry also needs its \
             exact margin. Open-box pre-quotes and promotion quotes share this poll"
                .to_owned(),
        )
    } else {
        (
            NodeState::Ready,
            "entries the 20-level book decided skip the quote (PRE-6)".to_owned(),
        )
    };
    node(Node::PreTrade, "Quote + margin", state, reason, facts)
}
