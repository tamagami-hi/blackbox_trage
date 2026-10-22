use super::{EdgeView, Node, Snapshot};
use crate::control::Algorithm;

fn working(snapshot: &Snapshot) -> bool {
    snapshot.watcher.configured && matches!(snapshot.watcher.run_state, "running" | "draining")
}

fn entry_count(snapshot: &Snapshot) -> u64 {
    let view = &snapshot.execution;
    view.entries_accepted
        + view.entries_refused_duplicate
        + view.entries_refused_unsettled
        + view.entries_refused_stock_option
        + view.entries_refused_order_window
        + view.entries_refused_draining
        + view.entries_refused_quote
        + view.entries_unquoted
        + view.entries_margin_unmeasured
        + view.entries_refused_exact_margin
}

fn recovery_count(snapshot: &Snapshot) -> u64 {
    let view = &snapshot.execution;
    view.exits_accepted
        + view.exits_refused_unknown
        + view.exits_refused_quote
        + view.exits_unquoted
        + view.unwinds_accepted
        + view.unwinds_refused_unknown
        + view.retries
        + view.requotes
        + view.rewinds
        + view.status_reads
}

pub(super) fn edges(snapshot: &Snapshot) -> Vec<EdgeView> {
    let execution = &snapshot.execution;
    let running = working(snapshot);
    let live_boxes = execution.live.open > 0;
    let live_orders = snapshot.settings.live_for(Algorithm::BoxArbitrage) || live_boxes;
    let updates_open = snapshot.feed.sockets.rows.iter().any(|socket| {
        socket.socket == crate::dhan::sockets::Socket::OrderUpdate.label()
            && socket.standing == "open"
    });
    let outcomes = execution.entries_established
        + execution.entries_aborted
        + execution.entries_missed
        + execution.exits_settled
        + execution.unwinds_flattened;
    let edge = |from, to, carries, count, enabled| EdgeView {
        from,
        to,
        carries,
        count,
        enabled,
    };
    vec![
        edge(
            Node::Session,
            Node::Feed,
            "session",
            None,
            snapshot.feed.connected,
        ),
        edge(
            Node::Feed,
            Node::Selector,
            "frames",
            Some(snapshot.feed.frames),
            running,
        ),
        edge(
            Node::Feed,
            Node::Watcher,
            "5-level books",
            Some(snapshot.feed.frames),
            running,
        ),
        edge(Node::Feed, Node::MarginSense, "touch prices", None, running),
        edge(
            Node::Selector,
            Node::MarginSense,
            "strike windows",
            Some(snapshot.evaluation.selector_rebuilds),
            running,
        ),
        edge(
            Node::Selector,
            Node::Watcher,
            "strike windows",
            Some(snapshot.evaluation.selector_rebuilds),
            running,
        ),
        edge(
            Node::MarginSense,
            Node::Watcher,
            "margin table",
            None,
            running,
        ),
        edge(
            Node::Watcher,
            Node::PreTrade,
            "entries / exits",
            Some(entry_count(snapshot) + recovery_count(snapshot)),
            running,
        ),
        edge(
            Node::PreTrade,
            Node::Executioner,
            "commands",
            Some(
                execution.entries_accepted + execution.exits_accepted + execution.unwinds_accepted,
            ),
            running,
        ),
        edge(
            Node::PreTrade,
            Node::Watcher,
            "quotes / refusals",
            None,
            running,
        ),
        edge(
            Node::OrderUpdates,
            Node::Executioner,
            "broker updates",
            Some(execution.broker_updates),
            updates_open || live_orders,
        ),
        edge(
            Node::Executioner,
            Node::Watcher,
            "exposure",
            Some(outcomes),
            running,
        ),
        edge(
            Node::Executioner,
            Node::Broker,
            "live orders",
            None,
            live_orders,
        ),
        edge(
            Node::Executioner,
            Node::Collector,
            "journal",
            Some(snapshot.collector.journal_records as u64),
            true,
        ),
        edge(
            Node::Collector,
            Node::Database,
            "projections",
            Some(snapshot.collector.rows_written),
            snapshot.collector.database_configured,
        ),
        edge(
            Node::Collector,
            Node::Telegram,
            "notices",
            Some(snapshot.collector.notices_sent),
            snapshot.settings.telegram_updates,
        ),
    ]
}
