use super::{EdgeView, Node, Snapshot};

fn entries_enabled(snapshot: &Snapshot) -> bool {
    snapshot.watcher.configured
        && snapshot.watcher.run_state == "running"
        && !snapshot.watcher.entries_stopped
        && !snapshot.watcher.past_entries_stop
        && !snapshot.settings.kill_switch
}

fn working(snapshot: &Snapshot) -> bool {
    snapshot.watcher.configured && matches!(snapshot.watcher.run_state, "running" | "draining")
}

fn entry_count(snapshot: &Snapshot) -> u64 {
    let view = &snapshot.execution;
    view.entries_accepted
        + view.entries_refused_duplicate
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
        + view.rewinds
        + view.status_reads
}

pub(super) fn edges(snapshot: &Snapshot) -> Vec<EdgeView> {
    let execution = &snapshot.execution;
    let profile = snapshot.profiles.active_profile();
    let feed_enabled = profile.is_none_or(|profile| profile.watcher.twenty_level_feed);
    let confirming = profile.is_some_and(|profile| profile.watcher.twenty_level_confirmation);
    let promoting =
        feed_enabled && profile.is_some_and(|profile| profile.watcher.quote_before_depth);
    let prequoted =
        !feed_enabled || profile.is_some_and(|profile| profile.exits.prequote_percent.is_some());
    let running = working(snapshot);
    let entries = entries_enabled(snapshot);
    let live_boxes = execution.live.open > 0;
    let live_orders = snapshot.settings.live_trading || live_boxes;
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
        edge(
            Node::Selector,
            Node::MarginSense,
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
            Node::Depth,
            if promoting {
                "quoted watchlist"
            } else {
                "watchlist"
            },
            None,
            running && feed_enabled,
        ),
        edge(
            Node::Depth,
            Node::StageTwo,
            "20-level books",
            Some(snapshot.feed.depth.frames),
            entries && feed_enabled && confirming,
        ),
        edge(
            Node::Watcher,
            Node::StageTwo,
            "entry checks",
            None,
            entries && feed_enabled && confirming,
        ),
        edge(
            Node::StageTwo,
            Node::PreTrade,
            "entries",
            Some(entry_count(snapshot)),
            entries && feed_enabled && confirming,
        ),
        edge(
            Node::Watcher,
            Node::PreTrade,
            if confirming {
                "exit / recovery"
            } else {
                "entries / exits"
            },
            Some(recovery_count(snapshot) + if confirming { 0 } else { entry_count(snapshot) }),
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
            if promoting || prequoted {
                "quotes / refusals"
            } else {
                "refusals"
            },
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
            Node::Depth,
            "open legs",
            None,
            feed_enabled && (execution.open_boxes > 0 || execution.awaiting_unwind > 0),
        ),
        edge(
            Node::Depth,
            Node::Watcher,
            "box marks",
            Some(snapshot.feed.depth.frames),
            running && feed_enabled && !prequoted && execution.open_boxes > 0,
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
