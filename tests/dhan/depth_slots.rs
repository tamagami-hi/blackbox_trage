use super::*;

fn leg(id: u32) -> Subscription {
    Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: id.to_string(),
    }
}

fn legs(range: std::ops::Range<u32>) -> Vec<Subscription> {
    range.map(leg).collect()
}

#[test]
fn the_first_fifty_fill_one_connection_before_a_second_opens() {
    let slots = plan_slots(&[], &legs(0..60), MAX_DEPTH_CONNECTIONS);

    assert_eq!(slots.len(), MAX_DEPTH_CONNECTIONS);
    assert_eq!(slots[0].len(), DEEP_PER_CONNECTION);
    assert_eq!(slots[1].len(), 10);
    assert!(slots[2].is_empty());
}

#[test]
fn nothing_past_the_connection_budget_is_subscribed_and_priority_decides_what_fits() {
    let slots = plan_slots(&[], &legs(0..200), MAX_DEPTH_CONNECTIONS);

    let placed: usize = slots.iter().map(BTreeSet::len).sum();
    assert_eq!(
        placed,
        MAX_DEPTH_CONNECTIONS * DEEP_PER_CONNECTION,
        "at most three connections of fifty"
    );
    assert!(
        slots.iter().any(|slot| slot.contains(&leg(0))),
        "the first wanted, an open box's leg, must be placed"
    );
    assert!(
        !slots.iter().any(|slot| slot.contains(&leg(199))),
        "the last wanted must be the one left out"
    );
}

#[test]
fn a_contract_already_on_a_connection_stays_there_when_the_wanted_list_reorders() {
    let first = plan_slots(&[], &legs(0..60), MAX_DEPTH_CONNECTIONS);
    let mut reordered = legs(0..60);
    reordered.reverse();

    let second = plan_slots(&first, &reordered, MAX_DEPTH_CONNECTIONS);

    assert_eq!(
        second, first,
        "a reorder alone must not move a subscription"
    );
}

#[test]
fn a_contract_no_longer_wanted_leaves_and_its_place_is_reused() {
    let first = plan_slots(&[], &legs(0..50), MAX_DEPTH_CONNECTIONS);
    let mut next = legs(1..50);
    next.push(leg(500));

    let second = plan_slots(&first, &next, MAX_DEPTH_CONNECTIONS);

    assert!(!second[0].contains(&leg(0)));
    assert!(second[0].contains(&leg(500)));
    assert!(
        second[1].is_empty(),
        "the freed place is reused, so no second connection opens"
    );
}

#[test]
fn a_lowered_limit_closes_the_last_connections() {
    let first = plan_slots(&[], &legs(0..120), MAX_DEPTH_CONNECTIONS);

    let shed = plan_slots(&first, &legs(0..120), 1);

    assert_eq!(shed.len(), 1);
    assert_eq!(shed[0], first[0]);
    let none = plan_slots(&first, &legs(0..120), 0);
    assert!(
        none.is_empty(),
        "a limit of zero opens no depth connection at all"
    );
}

#[test]
fn a_leg_shared_by_two_boxes_is_subscribed_once() {
    let slots = plan_slots(&[], &[leg(1), leg(2), leg(1)], MAX_DEPTH_CONNECTIONS);

    assert_eq!(slots[0].len(), 2);
}

#[test]
fn changes_name_what_to_subscribe_and_what_to_drop() {
    let live: BTreeSet<Subscription> = legs(0..3).into_iter().collect();
    let next: BTreeSet<Subscription> = legs(1..4).into_iter().collect();

    let (added, removed) = changes(&live, &next);

    assert_eq!(added, vec![leg(3)]);
    assert_eq!(removed, vec![leg(0)]);
}
