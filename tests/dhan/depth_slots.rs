use super::*;

fn leg(id: u32) -> Subscription {
    Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: id.to_string(),
    }
}

fn want(id: u32, tier: Tier) -> Want {
    Want {
        instrument: leg(id),
        tier,
    }
}

fn open_legs_of(range: std::ops::Range<u32>) -> Vec<Want> {
    range.map(|id| want(id, Tier::OpenLeg)).collect()
}

fn near(range: std::ops::Range<u32>) -> Vec<Want> {
    range.map(|id| want(id, Tier::Near)).collect()
}

fn all_live() -> [bool; MAX_DEPTH_CONNECTIONS] {
    [true; MAX_DEPTH_CONNECTIONS]
}

fn placed(slots: &Slots) -> usize {
    slots.iter().map(BTreeSet::len).sum()
}

#[test]
fn the_first_fifty_fill_one_connection_before_a_second_opens() {
    let slots = plan_slots(
        &[],
        &open_legs_of(0..60),
        &all_live(),
        MAX_DEPTH_CONNECTIONS,
    );

    assert_eq!(slots.len(), MAX_DEPTH_CONNECTIONS);
    assert_eq!(slots[0].len(), DEEP_PER_CONNECTION);
    assert_eq!(slots[1].len(), 10);
    assert!(slots[2].is_empty());
}

#[test]
fn nothing_past_the_connection_budget_is_subscribed_and_priority_decides_what_fits() {
    let slots = plan_slots(
        &[],
        &open_legs_of(0..300),
        &all_live(),
        MAX_DEPTH_CONNECTIONS,
    );

    assert_eq!(
        placed(&slots),
        MAX_DEPTH_CONNECTIONS * DEEP_PER_CONNECTION,
        "four connections of fifty is the absolute ceiling"
    );
    assert!(
        slots.iter().any(|slot| slot.contains(&leg(0))),
        "the first wanted, an open box's leg, must be placed"
    );
    assert!(
        !slots.iter().any(|slot| slot.contains(&leg(299))),
        "the last wanted must be the one left out"
    );
}

#[test]
fn a_contract_already_on_a_connection_stays_there_when_the_wanted_list_reorders() {
    let first = plan_slots(
        &[],
        &open_legs_of(0..60),
        &all_live(),
        MAX_DEPTH_CONNECTIONS,
    );
    let mut reordered = open_legs_of(0..60);
    reordered.reverse();

    let second = plan_slots(&first, &reordered, &all_live(), MAX_DEPTH_CONNECTIONS);

    assert_eq!(
        second, first,
        "a reorder alone must not move a subscription"
    );
}

#[test]
fn a_contract_no_longer_wanted_leaves_and_its_place_is_reused() {
    let first = plan_slots(
        &[],
        &open_legs_of(0..50),
        &all_live(),
        MAX_DEPTH_CONNECTIONS,
    );
    let mut next = open_legs_of(1..50);
    next.push(want(500, Tier::OpenLeg));

    let second = plan_slots(&first, &next, &all_live(), MAX_DEPTH_CONNECTIONS);

    assert!(!second[0].contains(&leg(0)));
    assert!(second[0].contains(&leg(500)));
    assert!(
        second[1].is_empty(),
        "the freed place is reused, so no second connection opens"
    );
}

#[test]
fn a_lowered_limit_closes_the_last_connections() {
    let first = plan_slots(
        &[],
        &open_legs_of(0..120),
        &all_live(),
        MAX_DEPTH_CONNECTIONS,
    );

    let shed = plan_slots(&first, &open_legs_of(0..120), &all_live(), 1);

    assert_eq!(shed.len(), 1);
    assert_eq!(shed[0], first[0]);
    let none = plan_slots(&first, &open_legs_of(0..120), &all_live(), 0);
    assert!(
        none.is_empty(),
        "a limit of zero opens no depth connection at all"
    );
}

#[test]
fn a_leg_shared_by_two_boxes_is_subscribed_once() {
    let slots = plan_slots(
        &[],
        &[
            want(1, Tier::OpenLeg),
            want(2, Tier::OpenLeg),
            want(1, Tier::Qualifying),
        ],
        &all_live(),
        MAX_DEPTH_CONNECTIONS,
    );

    assert_eq!(slots[0].len(), 2);
}

#[test]
fn changes_name_what_to_subscribe_and_what_to_drop() {
    let live: BTreeSet<Subscription> = (0..3).map(leg).collect();
    let next: BTreeSet<Subscription> = (1..4).map(leg).collect();

    let (added, removed) = changes(&live, &next);

    assert_eq!(added, vec![leg(3)]);
    assert_eq!(removed, vec![leg(0)]);
}

#[test]
fn the_base_is_two_and_the_next_socket_opens_one_box_short_of_what_the_open_ones_carry() {
    assert_eq!(BASE_DEPTH_SOCKETS, 2);
    assert_eq!(MAX_DEPTH_CONNECTIONS, 4);
    assert_eq!(
        THIRD_SOCKET_CONTRACTS, 96,
        "96 of the 100 two sockets carry: the operator's 24 boxes (FEED-7)"
    );
    assert_eq!(
        FOURTH_SOCKET_CONTRACTS, 146,
        "146 of the 150 three sockets carry"
    );

    assert_eq!(sockets_wanted(95, &[], 4), 2, "95 contracts still fit");
    assert_eq!(
        sockets_wanted(96, &[], 4),
        3,
        "one box short of full, so the third opens before a box has nowhere to go"
    );
    assert_eq!(sockets_wanted(145, &[], 4), 3, "145 contracts still fit");
    assert_eq!(
        sockets_wanted(146, &[], 4),
        4,
        "in paper the fourth slot is free, so it opens"
    );
}

#[test]
fn live_trading_holds_the_fifth_socket_back_so_three_depth_sockets_are_the_most() {
    assert_eq!(depth_ceiling(true, 0), DEPTH_SOCKETS_WITH_LIVE);
    assert_eq!(depth_ceiling(false, 0), MAX_DEPTH_CONNECTIONS);
    assert_eq!(
        sockets_wanted(300, &[], depth_ceiling(true, 0)),
        3,
        "the order update socket takes the fifth, so live never holds more than three depth \
         sockets"
    );
    assert_eq!(
        sockets_wanted(300, &[], depth_ceiling(false, 0)),
        4,
        "paper has no order update socket, so the fourth is free"
    );
}

#[test]
fn an_805_lowers_the_ceiling_for_the_session() {
    assert_eq!(depth_ceiling(false, 1), 3);
    assert_eq!(depth_ceiling(true, 1), 2);
    assert_eq!(depth_ceiling(true, 3), 0);
    assert_eq!(
        sockets_wanted(300, &[], depth_ceiling(false, 2)),
        2,
        "two 805s leave the base two and nothing more"
    );
}

#[test]
fn turning_live_on_with_four_open_shrinks_to_three_and_the_legs_move() {
    let four = plan_slots(&[], &open_legs_of(0..200), &all_live(), 4);
    assert_eq!(placed(&four), 200);

    let three = plan_slots(&four, &open_legs_of(0..200), &all_live(), 3);

    assert_eq!(three.len(), 3);
    assert_eq!(
        placed(&three),
        150,
        "the lowest-ranked dynamic socket goes before the order update socket opens"
    );
    assert!(
        (0..150).all(|id| three.iter().any(|slot| slot.contains(&leg(id)))),
        "the highest-ranked legs keep their places"
    );
}

#[test]
fn a_dynamic_socket_stays_while_it_carries_contracts_and_closes_once_it_has_emptied() {
    let held = plan_slots(&[], &open_legs_of(0..120), &all_live(), 3);
    assert!(!held[2].is_empty());

    assert_eq!(
        sockets_wanted(60, &held, 4),
        3,
        "demand fell under the trigger, but contracts stay on their socket (FEED-6)"
    );

    let emptied = plan_slots(&held, &open_legs_of(0..40), &all_live(), 3);
    assert!(emptied[2].is_empty(), "its boxes closed or lingered out");
    assert_eq!(
        sockets_wanted(40, &emptied, 4),
        BASE_DEPTH_SOCKETS,
        "an empty dynamic socket closes; the base two never close by choice"
    );
}

#[test]
fn a_dropped_sockets_open_legs_are_placed_on_a_live_socket_in_the_same_plan() {
    let held = plan_slots(&[], &open_legs_of(0..120), &all_live(), 3);
    let stranded: Vec<Subscription> = held[1].iter().cloned().collect();
    assert_eq!(stranded.len(), DEEP_PER_CONNECTION);

    let down = [true, false, true, true];
    let planned = plan_slots(&held, &open_legs_of(0..120), &down, 3);

    assert!(
        planned[1].is_empty(),
        "a socket that is down or held is unavailable, so nothing waits on it"
    );
    assert!(
        stranded
            .iter()
            .all(|leg| planned[0].contains(leg) || planned[2].contains(leg)),
        "its open boxes' legs move to a live socket in the same plan, not on the next pass"
    );
    assert_eq!(placed(&planned), 100, "two live sockets carry a hundred");
}

#[test]
fn near_boxes_are_displaced_before_an_open_boxes_legs() {
    let mut wanted = open_legs_of(0..80);
    wanted.extend(near(800..820));
    let held = plan_slots(&[], &wanted, &all_live(), 2);
    assert_eq!(placed(&held), 100, "eighty open legs and twenty near ones");

    let down = [true, false, false, false];
    let planned = plan_slots(&held, &wanted, &down, 2);

    assert_eq!(placed(&planned), DEEP_PER_CONNECTION);
    assert!(
        (0..50).all(|id| planned[0].contains(&leg(id))),
        "the open boxes' legs take the room that is left"
    );
    assert!(
        (800..820).all(|id| !planned[0].contains(&leg(id))),
        "the lowest-ranked near boxes are displaced first, and wait"
    );
}
