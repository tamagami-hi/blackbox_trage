use super::super::views::Phase;
use super::super::{FEED_SILENCE_LIMIT_MS, Snapshot};
use super::{Node, NodeState, NodeView, node};

fn millis(ms: Option<impl std::fmt::Display>) -> String {
    ms.map_or_else(|| "—".to_owned(), |ms| format!("{ms} ms"))
}

pub(in super::super) fn feed(snapshot: &Snapshot, now_ms: i64) -> NodeView {
    let view = &snapshot.feed;
    let facts = vec![
        (
            "updates a second",
            view.market_data.updates_last_second.to_string(),
        ),
        ("frame age", millis(snapshot.feed_age_ms(now_ms))),
        ("books missing", view.market_data.books.missing.to_string()),
        ("disconnects", view.disconnects.to_string()),
        ("last recovery", millis(view.last_recovery_ms)),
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
    node(Node::Feed, "Main feed", state, reason, facts)
}
