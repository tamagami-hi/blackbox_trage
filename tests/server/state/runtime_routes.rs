use super::*;

use crate::control::fixtures::sane;
use crate::control::profiles::Profile;
use crate::server::state::{now_millis, snapshot::Snapshot};

fn snapshot_with_profile(profile: Profile) -> (Snapshot, i64) {
    let now = now_millis();
    let mut snapshot = Snapshot::new(now);
    snapshot.profiles.save("routing", profile, now).unwrap();
    snapshot.profiles.apply("routing", 1, None, now).unwrap();
    snapshot.watcher.configured = true;
    snapshot.watcher.run_state = "running";
    snapshot.execution.mode = "paper";
    snapshot.execution.recovered = true;
    (snapshot, now)
}

fn edge(view: &RuntimeView, from: Node, to: Node) -> &EdgeView {
    view.edges
        .iter()
        .find(|edge| edge.from == from && edge.to == to)
        .unwrap_or_else(|| panic!("{from:?} to {to:?} must be published"))
}

fn card(view: &RuntimeView, node: Node) -> &NodeView {
    view.nodes.iter().find(|card| card.node == node).unwrap()
}

#[test]
fn confirmation_off_bypasses_stage_two_and_sends_entries_to_the_quote_checks() {
    let (snapshot, now) = snapshot_with_profile(sane());
    let view = of(&snapshot, now);

    assert_eq!(
        format!("{:?}", card(&view, Node::StageTwo).state),
        "Bypassed"
    );
    assert!(edge(&view, Node::Watcher, Node::PreTrade).enabled);
    assert!(!edge(&view, Node::Watcher, Node::StageTwo).enabled);
    assert!(!edge(&view, Node::StageTwo, Node::PreTrade).enabled);
    assert!(card(&view, Node::PreTrade).reason.contains("quote"));
}

#[test]
fn confirmation_on_routes_entry_checks_through_stage_two_and_recovery_directly() {
    let mut profile = sane();
    profile.watcher.twenty_level_confirmation = true;
    let (mut snapshot, now) = snapshot_with_profile(profile);
    snapshot.execution.entries_accepted = 3;
    snapshot.execution.exits_accepted = 2;
    snapshot.execution.unwinds_accepted = 1;
    let view = of(&snapshot, now);

    assert!(edge(&view, Node::Watcher, Node::StageTwo).enabled);
    assert!(edge(&view, Node::StageTwo, Node::PreTrade).enabled);
    assert_eq!(edge(&view, Node::StageTwo, Node::PreTrade).count, Some(3));
    assert!(edge(&view, Node::Watcher, Node::PreTrade).enabled);
    assert_eq!(edge(&view, Node::Watcher, Node::PreTrade).count, Some(3));
    assert_eq!(
        edge(&view, Node::PreTrade, Node::Executioner).count,
        Some(6)
    );
}

#[test]
fn a_saved_but_unapplied_confirmation_setting_cannot_change_the_route() {
    let (mut snapshot, now) = snapshot_with_profile(sane());
    let mut draft = sane();
    draft.watcher.twenty_level_confirmation = true;
    snapshot.profiles.save("routing", draft, now + 1).unwrap();

    let view = of(&snapshot, now);
    assert!(!edge(&view, Node::StageTwo, Node::PreTrade).enabled);

    snapshot
        .profiles
        .apply("routing", 2, Some(1), now + 2)
        .unwrap();
    assert!(edge(&of(&snapshot, now), Node::StageTwo, Node::PreTrade).enabled);
}

#[test]
fn promotion_quotes_go_through_pre_trade_before_depth_subscription() {
    let (mut snapshot, now) = snapshot_with_profile(sane());
    let quoted = of(&snapshot, now);

    assert!(edge(&quoted, Node::Watcher, Node::Depth).enabled);
    assert_eq!(
        edge(&quoted, Node::Watcher, Node::Depth).carries,
        "quoted watchlist"
    );
    assert!(
        edge(&quoted, Node::PreTrade, Node::Watcher)
            .carries
            .contains("quotes")
    );

    let mut profile = sane();
    profile.watcher.quote_before_depth = false;
    snapshot.profiles.save("routing", profile, now + 1).unwrap();
    snapshot
        .profiles
        .apply("routing", 2, Some(1), now + 2)
        .unwrap();
    let direct = of(&snapshot, now);
    assert!(edge(&direct, Node::Watcher, Node::Depth).enabled);
    assert_eq!(
        edge(&direct, Node::Watcher, Node::Depth).carries,
        "watchlist"
    );
}

#[test]
fn a_disabled_entry_stage_does_not_disable_open_box_depth_tracking() {
    let (mut snapshot, now) = snapshot_with_profile(sane());
    snapshot.execution.open_boxes = 1;
    snapshot.feed.depth.sockets = 2;
    let view = of(&snapshot, now);

    assert!(!edge(&view, Node::Depth, Node::StageTwo).enabled);
    assert!(edge(&view, Node::Depth, Node::Watcher).enabled);
    assert!(edge(&view, Node::Executioner, Node::Depth).enabled);
    assert!(card(&view, Node::StageTwo).reason.contains("bypass"));
}

#[test]
fn an_idle_or_draining_entry_stage_never_claims_to_be_evaluating_entries() {
    let mut profile = sane();
    profile.watcher.twenty_level_confirmation = true;
    let (mut snapshot, now) = snapshot_with_profile(profile);
    snapshot.watcher.run_state = "stopped";
    let stopped = of(&snapshot, now);
    assert_eq!(card(&stopped, Node::StageTwo).state, NodeState::Waiting);
    assert!(!edge(&stopped, Node::StageTwo, Node::PreTrade).enabled);

    snapshot.watcher.run_state = "draining";
    let draining = of(&snapshot, now);
    assert_eq!(card(&draining, Node::StageTwo).state, NodeState::Blocked);
    assert!(!edge(&draining, Node::StageTwo, Node::PreTrade).enabled);
    assert!(edge(&draining, Node::Watcher, Node::PreTrade).enabled);
}

#[test]
fn the_kill_switch_stops_entry_confirmation_and_the_paper_broker_lane() {
    let mut profile = sane();
    profile.watcher.twenty_level_confirmation = true;
    let (mut snapshot, now) = snapshot_with_profile(profile);
    snapshot.settings.kill_switch = true;
    let view = of(&snapshot, now);

    assert_eq!(card(&view, Node::StageTwo).state, NodeState::Halted);
    assert!(!edge(&view, Node::StageTwo, Node::PreTrade).enabled);
    assert!(!edge(&view, Node::Executioner, Node::Broker).enabled);
}

#[test]
fn the_websocket_off_bypasses_depth_and_stage_two_and_tracks_open_boxes_on_the_quote() {
    let mut profile = sane();
    profile.watcher.twenty_level_feed = false;
    profile.watcher.quote_before_depth = true;
    let (mut snapshot, now) = snapshot_with_profile(profile);
    snapshot.execution.open_boxes = 1;
    let view = of(&snapshot, now);

    assert_eq!(card(&view, Node::Depth).state, NodeState::Bypassed);
    assert_eq!(card(&view, Node::StageTwo).state, NodeState::Bypassed);
    for (from, to) in [
        (Node::Watcher, Node::Depth),
        (Node::Depth, Node::StageTwo),
        (Node::Watcher, Node::StageTwo),
        (Node::StageTwo, Node::PreTrade),
        (Node::Executioner, Node::Depth),
        (Node::Depth, Node::Watcher),
    ] {
        assert!(!edge(&view, from, to).enabled, "{from:?} to {to:?}");
    }
    assert!(edge(&view, Node::Watcher, Node::PreTrade).enabled);
    assert_eq!(
        edge(&view, Node::Watcher, Node::PreTrade).carries,
        "entries / exits"
    );
    assert_eq!(
        edge(&view, Node::PreTrade, Node::Watcher).carries,
        "quotes / refusals"
    );
}
