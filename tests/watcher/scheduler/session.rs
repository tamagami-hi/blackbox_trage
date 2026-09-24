use super::*;
use crate::watcher::config::SessionClock;

#[test]
fn entries_stop_at_the_profiles_close_by_and_exits_carry_on() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (_held, exposure) = exposed(vec![held_at(&base, 0)], &[]);
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.close_by_minute = 14 * 60 + 30;
    let mut watcher = Watcher::new(
        settings,
        generous_margin_settings(),
        running(),
        crate::margin::admission::detached(),
        exposure,
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);

    watcher.note_clock(SessionClock {
        day: 20_720,
        minute: 14 * 60 + 29,
    });
    let before = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(before.proposals.len(), 1);
    assert!(!watcher.stats().past_close_by);

    watcher.note_clock(SessionClock {
        day: 20_720,
        minute: 14 * 60 + 30,
    });
    let after = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        after.proposals.is_empty(),
        "the profile's close-by stops entries even while the session's 15:20 has not come"
    );
    assert!(watcher.stats().past_close_by);
    assert_eq!(watcher.stats().entries_after_close_by, 1);
    assert!(
        !after.exits.is_empty(),
        "a held box is still watched for its exit"
    );
}

#[test]
fn a_held_box_inside_its_expiry_window_is_closed_even_when_it_would_hold() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let expiry = 20_720;
    let mut quiet = held_at(&base, 0);
    quiet.position.entry_charges_incurred = Money::from_rupees(100_000);
    quiet.expiry_day = Some(expiry);
    let (_held, exposure) = exposed(vec![quiet], &[]);
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.expiry_safety_minutes = 45;
    let mut watcher = Watcher::new(
        settings,
        generous_margin_settings(),
        running(),
        crate::margin::admission::detached(),
        exposure,
        crate::execution::line::detached(),
    );
    let close = crate::market::session::CLOSE_MINUTE;

    watcher.note_clock(SessionClock {
        day: expiry,
        minute: close - 46,
    });
    let outside =
        watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        outside.exits.is_empty(),
        "a box at a loss holds outside the window"
    );

    watcher.note_clock(SessionClock {
        day: expiry,
        minute: close - 45,
    });
    let inside = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(inside.exits.len(), 1);
    assert_eq!(inside.exits[0].reason.label(), "EXPIRY_SAFETY");
}
