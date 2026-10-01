use super::super::depth::DepthFeedView;
use super::super::sockets::SocketBudgetView;
use super::super::views::Phase;
use super::super::{FEED_SILENCE_LIMIT_MS, Snapshot};
use super::{Node, NodeState, NodeView, node};
use crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS;
use crate::dhan::sockets::Socket;
use crate::metrics::latency::Spread;

fn millis(micros: u64) -> String {
    format!("{} ms", micros / 1_000)
}

fn lead(micros: i64) -> String {
    format!("{:+.1} ms", micros as f64 / 1_000.0)
}

fn spread(spread: Spread, none: &str) -> String {
    match (spread.p50, spread.worst) {
        (Some(p50), Some(worst)) => format!("p50 {}, worst {}", millis(p50), millis(worst)),
        _ => none.to_owned(),
    }
}

fn real_time(depth: &DepthFeedView, sockets: &SocketBudgetView) -> Vec<(&'static str, String)> {
    let real = &depth.real_time;
    let compared = real.compared > 0 || real.depth_touches + real.main_touches > 0;
    let reconnects: u64 = depth
        .connections
        .iter()
        .map(|connection| connection.connects.saturating_sub(1))
        .sum();
    let held = (0..MAX_DEPTH_CONNECTIONS)
        .map(|slot| Socket::Depth(slot).label())
        .filter(|label| {
            sockets
                .rows
                .iter()
                .any(|row| row.socket == *label && row.held_ms_left.is_some())
        })
        .count();
    let open = depth
        .connections
        .iter()
        .filter(|connection| connection.open)
        .count();
    vec![
        (
            "20-level updates a second",
            if compared {
                format!(
                    "{} against the main feed's {}, on {} contracts with both books live",
                    real.depth_updates_last_second, real.main_updates_last_second, real.compared
                )
            } else {
                "no contract has both its books live yet, so the feeds are not compared".to_owned()
            },
        ),
        (
            "touch changes",
            if compared {
                format!(
                    "{} on 20 levels, {} on the main feed, {} shown by both",
                    real.depth_touches, real.main_touches, real.matched
                )
            } else {
                "none compared yet".to_owned()
            },
        ),
        (
            "20-level lead",
            match (real.lead_us.p50, real.lead_us.p90) {
                (Some(p50), Some(p90)) => format!(
                    "median {}, 90th percentile {}, over {} touches shown by both",
                    lead(p50),
                    lead(p90),
                    real.lead_us.samples
                ),
                _ => "no touch shown by both feeds yet".to_owned(),
            },
        ),
        (
            "touches missed",
            format!(
                "{} by the 20-level feed, {} by the main feed",
                real.missed_by_depth, real.missed_by_main
            ),
        ),
        (
            "20-level first book",
            spread(depth.latency.first_book, "no book has completed yet"),
        ),
        (
            "20-level connect",
            format!(
                "{}, {reconnects} reconnects",
                spread(depth.latency.connect, "no depth socket has opened yet")
            ),
        ),
        (
            "depth sockets",
            format!(
                "{open} open, {held} held for the 40 s window, {} given up",
                depth.shed
            ),
        ),
    ]
}

pub(in super::super) fn feed(snapshot: &Snapshot, now_ms: i64) -> NodeView {
    let view = &snapshot.feed;
    let mut facts = vec![
        ("frames", view.frames.to_string()),
        ("generation", view.market_data.generation.to_string()),
        (
            "updates last second",
            view.market_data.updates_last_second.to_string(),
        ),
        ("books missing", view.market_data.books.missing.to_string()),
    ];
    facts.extend(real_time(&view.depth, &view.sockets));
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
