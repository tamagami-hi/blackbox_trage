use super::super::views::Phase;
use super::super::{FEED_SILENCE_LIMIT_MS, Snapshot, environment};
use super::{Node, NodeState, NodeView, node};
use crate::control::Switch;
use crate::market::session::MarketState;
use crate::storage::db::Health;

fn reported(value: &str) -> String {
    if value.is_empty() {
        "not reported".to_owned()
    } else {
        value.to_owned()
    }
}

pub(super) fn feed(snapshot: &Snapshot, now_ms: i64) -> NodeView {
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

pub(super) fn selector(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.evaluation;
    let spots = &snapshot.feed.market_data.spot_quotes;
    let facts = vec![
        ("eligible", view.eligible_underlyings.to_string()),
        ("band", reported(view.band)),
        ("pairs", view.pairs.to_string()),
        ("recentres", view.recentres.to_string()),
        (
            "oldest spot",
            spots
                .age_ms
                .map_or_else(|| "none yet".to_owned(), |age| format!("{age} ms")),
        ),
    ];
    let (state, reason) = if snapshot.catalog.is_none() {
        (
            NodeState::Waiting,
            "no instrument universe is loaded".to_owned(),
        )
    } else if let Some(reason) = not_running(snapshot) {
        (NodeState::Waiting, reason)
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

fn not_running(snapshot: &Snapshot) -> Option<String> {
    let view = &snapshot.watcher;
    (!view.configured).then(|| {
        format!(
            "not running: {}",
            view.unconfigured_reason
                .as_deref()
                .unwrap_or("the watcher has not reported a pass")
        )
    })
}

pub(super) fn margin_sense(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.watcher;
    let facts = vec![
        ("budget", reported(&view.effective_budget)),
        (
            "committed",
            view.committed_margin
                .clone()
                .unwrap_or_else(|| "nothing held".to_owned()),
        ),
        (
            "table",
            format!(
                "{} of {} measured, {} stale, {} failed",
                view.margin_measured, view.margin_keys, view.margin_stale, view.margin_failed
            ),
        ),
        (
            "basis",
            "one lot per exact box at the touch, unverified".to_owned(),
        ),
        (
            "filtered out",
            format!(
                "{} over headroom, {} held by an exact figure over it, {} pending, {} unknown",
                view.insufficient_headroom,
                view.exact_above_headroom,
                view.margin_pending,
                view.margin_unknown
            ),
        ),
    ];
    let passed = view.depth_evaluated + view.depth_unpriced + view.touch_evaluated;
    let (state, reason) = if let Some(reason) = not_running(snapshot) {
        (NodeState::Waiting, reason)
    } else if view.authoritative_budget.is_none() {
        (
            NodeState::Blocked,
            "there is no authoritative budget".to_owned(),
        )
    } else if view.insufficient_headroom > 0 && passed == 0 {
        (
            NodeState::Blocked,
            "committed margin leaves no headroom for any box, so nothing reaches the watcher"
                .to_owned(),
        )
    } else if view.margin_keys > 0 && view.margin_measured < view.margin_keys {
        (
            NodeState::Recovering,
            format!(
                "the rotating table is warming: {} of {} boxes in the band measured; an \
                 unmeasured box blocks rather than counts as zero",
                view.margin_measured, view.margin_keys
            ),
        )
    } else if let Some(failure) = &view.margin_last_failure {
        (
            NodeState::Degraded,
            format!("the last margin call failed: {failure}"),
        )
    } else {
        (NodeState::Ready, "headroom is available".to_owned())
    };
    node(Node::MarginSense, "Margin Sense", state, reason, facts)
}

pub(super) fn watcher(snapshot: &Snapshot) -> NodeView {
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

pub(super) fn executioner(snapshot: &Snapshot) -> NodeView {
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

pub(super) fn broker(snapshot: &Snapshot) -> NodeView {
    if !environment().live_execution_built {
        return node(
            Node::Broker,
            "Dhan Broker",
            NodeState::NotBuilt,
            "only paper execution is built, so no order reaches Dhan",
            vec![("orders sent", "none".to_owned())],
        );
    }
    let facts = vec![("orders today", snapshot.execution.orders_today.to_string())];
    if snapshot.settings.value(Switch::LiveTrading) {
        return node(
            Node::Broker,
            "Dhan Broker",
            NodeState::Active,
            "live trading is on, so every new entry places real orders",
            facts,
        );
    }
    node(
        Node::Broker,
        "Dhan Broker",
        NodeState::Ready,
        "live trading is off: new entries trade on paper, and only a box opened live reaches Dhan",
        facts,
    )
}

pub(super) fn collector(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.collector;
    let backlog = view.journal_records.saturating_sub(view.projected_records);
    let facts = vec![
        ("notified to", format!("seq {}", view.notified_seq)),
        (
            "projected",
            format!("{} of {}", view.projected_records, view.journal_records),
        ),
        ("rows written", view.rows_written.to_string()),
        ("notices sent", view.notices_sent.to_string()),
    ];
    let (state, reason) = if let Some(error) = &view.projection_error {
        (
            NodeState::Degraded,
            format!("{backlog} records wait for PostgreSQL: {error}"),
        )
    } else if let Some(error) = &view.notice_error {
        (
            NodeState::Degraded,
            format!("a notification is held for retry: {error}"),
        )
    } else if view.runs == 0 {
        (
            NodeState::Waiting,
            "nothing has been journaled to collect yet".to_owned(),
        )
    } else if !view.database_configured {
        (
            NodeState::Ready,
            "outcomes are announced; with no database the journal stays the only history"
                .to_owned(),
        )
    } else {
        (
            NodeState::Ready,
            "every journaled record is projected".to_owned(),
        )
    };
    node(Node::Collector, "Collector", state, reason, facts)
}

pub(super) fn database(snapshot: &Snapshot) -> NodeView {
    let health = snapshot.storage.database;
    let facts = vec![("health", health.label().to_owned())];
    let (state, reason) = match health {
        Health::Disabled => (NodeState::Blocked, "no database is configured"),
        Health::Unreachable => (NodeState::Degraded, "the database is unreachable"),
        Health::Ready => (NodeState::Ready, "connected"),
    };
    node(Node::Database, "PostgreSQL", state, reason, facts)
}

pub(super) fn telegram(snapshot: &Snapshot) -> NodeView {
    let view = &snapshot.collector;
    let facts = vec![
        ("notices sent", view.notices_sent.to_string()),
        ("notified to", format!("seq {}", view.notified_seq)),
    ];
    let (state, reason) = if !environment().telegram_configured {
        (
            NodeState::Waiting,
            "TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID are not both set".to_owned(),
        )
    } else if !snapshot.settings.telegram_updates {
        (
            NodeState::Waiting,
            "message updates are switched off, so outcomes are journaled but not sent".to_owned(),
        )
    } else if let Some(error) = &view.notice_error {
        (
            NodeState::Degraded,
            format!("a notice is held for retry: {error}"),
        )
    } else {
        (NodeState::Ready, "outcomes reach the group".to_owned())
    };
    node(Node::Telegram, "Telegram", state, reason, facts)
}

pub(super) fn session(snapshot: &Snapshot) -> NodeView {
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
