use super::*;

const INTERVAL: Duration = Duration::from_millis(1_000);

fn spot(segment: ExchangeSegment, id: i32) -> Subscription {
    Subscription {
        segment,
        security_id: id.to_string(),
    }
}

fn the_days_spots() -> Vec<Subscription> {
    let mut spots: Vec<Subscription> = (1..=5).map(|id| spot(ExchangeSegment::IdxI, id)).collect();
    spots.extend((0..213).map(|at| spot(ExchangeSegment::NseEq, 10_000 + at)));
    spots
}

fn priced(spots: &[Subscription], units: i64) -> BTreeMap<Subscription, i64> {
    spots.iter().map(|spot| (spot.clone(), units)).collect()
}

fn desk_carried_at(at: Instant) -> SpotDesk {
    let desk = SpotDesk::default();
    let spots = the_days_spots();
    desk.carry(spots.clone());
    desk.every(INTERVAL);
    desk.absorb(&priced(&spots, 2_450_000_000), at, 1_790_000_000_000);
    desk
}

#[test]
fn spots_ride_only_once_an_interval_has_passed_since_they_last_arrived() {
    let arrived = Instant::now();
    let desk = desk_carried_at(arrived);

    assert_eq!(
        desk.due(
            arrived + INTERVAL - Duration::from_millis(1),
            Carrier::Quote
        ),
        0,
        "inside the selector's interval the spots are fresh enough, so no call carries them"
    );
    assert_eq!(
        desk.due(arrived + INTERVAL, Carrier::Quote),
        218,
        "once the interval has passed every spot of the day is due"
    );
}

#[test]
fn a_claim_holds_the_carriage_so_one_call_carries_the_spots_in_an_interval() {
    let arrived = Instant::now();
    let desk = desk_carried_at(arrived);
    let due = arrived + INTERVAL;

    let carried = desk
        .claim(due, 218, Carrier::Quote)
        .expect("the spots are due");
    assert_eq!(carried.len(), 218);
    assert!(
        desk.claim(due, 218, Carrier::Quote).is_none(),
        "a second carrier inside the same interval would carry them twice"
    );
    assert_eq!(
        desk.due(due, Carrier::Quote),
        0,
        "nothing else reserves room while they are carried"
    );

    desk.absorb(&priced(&carried, 2_451_000_000), due, 1_790_000_001_000);
    assert!(
        desk.claim(
            due + INTERVAL - Duration::from_millis(1),
            usize::MAX,
            Carrier::Quote
        )
        .is_none(),
        "the answer starts a new interval"
    );
}

#[test]
fn the_selectors_own_call_goes_only_when_no_quote_call_carried_the_spots_in_the_interval() {
    let morning = Instant::now();
    let desk = desk_carried_at(morning);
    let riding = morning + INTERVAL + Duration::from_millis(300);

    let carried = desk
        .claim(riding, 218, Carrier::Quote)
        .expect("a quote call carries the spots once they are due");
    desk.absorb(&priced(&carried, 2_452_000_000), riding, 1_790_000_001_300);

    let next_tick = morning + INTERVAL * 2;
    assert!(
        desk.claim(next_tick, usize::MAX, Carrier::Selector)
            .is_none(),
        "the selector's tick finds the spots carried 700 ms ago, inside its interval, so it sends \
         nothing of its own"
    );
    assert!(
        desk.claim(riding + INTERVAL, usize::MAX, Carrier::Selector)
            .is_some(),
        "no quote call carried them for a whole interval, so the selector sends its own"
    );
}

#[test]
fn a_failed_carry_leaves_the_spots_due_for_the_next_carrier() {
    let arrived = Instant::now();
    let desk = desk_carried_at(arrived);
    let due = arrived + INTERVAL;

    assert!(desk.claim(due, 218, Carrier::Quote).is_some());
    desk.release();

    assert_eq!(
        desk.due(due, Carrier::Quote),
        218,
        "nothing arrived, so the spots are as old as before and still due"
    );
}

#[test]
fn a_claim_that_would_not_fit_the_room_kept_is_refused() {
    let arrived = Instant::now();
    let desk = desk_carried_at(arrived);

    assert!(
        desk.claim(arrived + INTERVAL, 217, Carrier::Quote)
            .is_none(),
        "the batch kept room for fewer spots than the day has, so they wait for another call"
    );
}

#[test]
fn a_spot_absent_from_the_answer_keeps_its_old_price_and_age() {
    let morning = Instant::now();
    let desk = desk_carried_at(morning);
    let nifty = spot(ExchangeSegment::IdxI, 1);
    let banknifty = spot(ExchangeSegment::IdxI, 2);

    let later = morning + INTERVAL;
    let answer = BTreeMap::from([(nifty.clone(), 2_460_000_000)]);
    desk.absorb(&answer, later, 1_790_000_001_000);

    let spots = desk.latest();
    let key = |instrument: &Subscription| SpotKey::of(instrument).expect("a valid id");
    assert_eq!(spots.price_of(key(&nifty)), Some(2_460_000_000));
    assert_eq!(
        spots.price_of(key(&banknifty)),
        Some(2_450_000_000),
        "Dhan left it out, so it keeps the price it had"
    );
    assert_eq!(
        spots.oldest_ms(),
        Some(1_790_000_000_000),
        "and the age it had, so the console shows how old the oldest really is"
    );
}

#[test]
fn a_new_day_starts_with_no_price_and_nothing_is_due_without_an_interval() {
    let desk = SpotDesk::default();
    desk.carry(the_days_spots());

    assert_eq!(desk.latest().priced(), 0);
    assert_eq!(desk.latest().tracked(), 218);
    assert_eq!(
        desk.due(Instant::now(), Carrier::Quote),
        0,
        "with no selector running there is no interval, so no call carries the spots"
    );
}

#[test]
fn a_stopped_ride_leaves_the_spots_to_the_selectors_call_until_the_days_reset() {
    let arrived = Instant::now();
    let desk = desk_carried_at(arrived);
    let due = arrived + INTERVAL;

    assert!(
        desk.stop_riding(),
        "the first refused answer stops the riding"
    );
    assert!(
        !desk.stop_riding(),
        "a later one finds it stopped already, so the alert goes once"
    );
    assert_eq!(
        desk.due(due, Carrier::Quote),
        0,
        "no quote keeps room for the spots for the rest of the day"
    );
    assert!(desk.claim(due, 218, Carrier::Quote).is_none());
    assert!(
        desk.claim(due, usize::MAX, Carrier::Selector).is_some(),
        "the selector's own call carries them each interval instead"
    );

    desk.release();
    desk.restore_riding();
    assert_eq!(
        desk.due(due, Carrier::Quote),
        218,
        "the day's reset lets them ride again"
    );
}
