use super::*;
use crate::strategy::money::Money;

fn missed(box_id: &str) -> MissedBox {
    MissedBox {
        box_id: box_id.to_owned(),
        touch_net: Money::from_rupees(120),
        depth_net: None,
    }
}

#[test]
fn a_box_missed_on_every_pass_counts_once_for_the_day() {
    let mut seen = Seen::default();
    let mut view = MissedView::default();
    for pass in 0..5 {
        view.absorb(seen.first_sightings(&[missed("A|x|1|2|long")], 1_000 + pass));
    }

    assert_eq!(view.distinct, 1);
    assert_eq!(view.recent.len(), 1);
    assert_eq!(view.recent[0].first_seen_ms, 1_000);
    assert_eq!(view.recent[0].touch_net, "120.00");
    assert_eq!(view.recent[0].depth_net, None);
}

#[test]
fn the_newest_first_sighting_leads_and_the_list_stays_short() {
    let mut seen = Seen::default();
    let mut view = MissedView::default();
    for at in 0..(RECENT_MISSED + 5) {
        view.absorb(seen.first_sightings(&[missed(&format!("B|x|{at}|9|short"))], at as i64));
    }

    assert_eq!(
        view.distinct,
        RECENT_MISSED + 5,
        "the count keeps every distinct box"
    );
    assert_eq!(
        view.recent.len(),
        RECENT_MISSED,
        "the list keeps only the newest"
    );
    assert_eq!(
        view.recent[0].box_id,
        format!("B|x|{}|9|short", RECENT_MISSED + 4)
    );
}

#[test]
fn a_cleared_day_sees_the_same_box_afresh() {
    let mut seen = Seen::default();
    assert_eq!(seen.first_sightings(&[missed("C|x|1|2|long")], 1).len(), 1);
    seen.clear();
    assert_eq!(seen.first_sightings(&[missed("C|x|1|2|long")], 2).len(), 1);
}
