use super::*;
use crate::box_arbitrage::watcher::config::SessionClock;
use crate::box_arbitrage::watcher::monitor::DrainScope;

#[test]
fn entries_stop_at_the_profiles_close_by_and_exits_carry_on() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (_held, exposure) = exposed(vec![held_at(&base, 0)], &[]);
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.close_by_minute = 14 * 60 + 30;
    settings.entries_stop_minute = 14 * 60 + 30;
    let mut watcher = Watcher::new(
        settings,
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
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
    assert_eq!(watcher.stats().entries_after_entry_stop, 1);
    assert!(
        !after.exits.is_empty(),
        "a held box is still watched for its exit"
    );
}

#[test]
fn the_entry_stop_ends_proposals_while_an_open_box_still_exits_before_the_close_by() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (_held, exposure) = exposed(vec![held_at(&base, 0)], &[]);
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.entries_stop_minute = 15 * 60 + 10;
    settings.close_by_minute = 15 * 60 + 20;
    let mut watcher = Watcher::new(
        settings,
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    );
    watcher = crate::box_arbitrage::watcher::support::quoting(watcher, &base);
    funded(&mut watcher, &base, &selector);

    watcher.note_clock(SessionClock {
        day: 20_720,
        minute: 15 * 60 + 9,
    });
    let before = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(before.proposals.len(), 1);
    assert!(!watcher.stats().past_entries_stop);

    watcher.note_clock(SessionClock {
        day: 20_720,
        minute: 15 * 60 + 10,
    });
    let after = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        after.proposals.is_empty(),
        "no box is proposed from the entry stop"
    );
    assert!(watcher.stats().past_entries_stop);
    assert!(
        !watcher.stats().past_close_by,
        "the close-by has not come, so nothing is drained yet"
    );
    assert_eq!(watcher.stats().entries_after_entry_stop, 1);
    assert!(
        !after.exits.is_empty(),
        "the open box is still watched for its exit on its merits"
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
        exposure,
        crate::box_arbitrage::execution::line::detached(),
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

#[test]
fn carry_overnight_holds_only_at_the_session_end_and_never_past_an_expiry() {
    let make = |carry: bool| {
        let mut settings = config(ScanBand::Two, true, 1_200);
        settings.carry_overnight = carry;
        Watcher::new(
            settings,
            generous_margin_settings(),
            running(),
            nothing_exposed(),
            crate::box_arbitrage::execution::line::detached(),
        )
    };
    let at = |minute: i64| SessionClock { day: 1, minute };
    let entries_closed = RunState::Draining(crate::control::authority::Drain::EntriesClosed);
    let halting = RunState::Draining(crate::control::authority::Drain::Halting);
    let killed = RunState::Draining(crate::control::authority::Drain::Killed);

    let mut carrying = make(true);
    carrying.note_clock(at(15 * 60 + 21));
    assert_eq!(
        carrying.drain_scope(entries_closed, true),
        DrainScope::ExpiringToday
    );
    assert_eq!(carrying.drain_scope(killed, true), DrainScope::Everything);
    carrying.note_clock(at(14 * 60));
    assert_eq!(
        carrying.drain_scope(halting, false),
        DrainScope::Everything,
        "an operator's stop in the session closes the book; carry is for the session's end"
    );
    carrying.note_clock(at(15 * 60 + 31));
    assert_eq!(
        carrying.drain_scope(halting, true),
        DrainScope::ExpiringToday
    );

    let mut draining = make(false);
    draining.note_clock(at(15 * 60 + 21));
    assert_eq!(
        draining.drain_scope(entries_closed, true),
        DrainScope::Everything
    );
    assert_eq!(
        draining.drain_scope(RunState::Running, true),
        DrainScope::Everything,
        "carry off: close-by closes every box, auto start or not"
    );
    carrying.note_clock(at(15 * 60 + 1));
    assert_eq!(
        carrying.drain_scope(RunState::Running, true),
        DrainScope::ExpiringToday,
        "carry on: close-by closes only what expires today and holds the rest"
    );
    assert_eq!(
        draining.drain_scope(RunState::Running, false),
        DrainScope::Nothing
    );
}
