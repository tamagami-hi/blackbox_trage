use super::*;
use crate::margin::admission::Reservations;
use crate::margin::table::{Entry, MarginTable, key_space};
use crate::strategy::selector::ScanBand;
use crate::watcher::support::{box_ladder, generous_budget, planned, snapshot_with};

#[test]
fn only_measured_affordable_widths_reach_the_watcher_and_the_rest_say_why() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let directions = [Direction::Long, Direction::Short];
    let table = key_space(&snapshot, plan, &directions, ProductKind::Margin)
        .into_iter()
        .filter(|(key, _)| key.width <= 2)
        .fold(MarginTable::default(), |table, (key, _)| {
            let per_lot = if key.width == 1 {
                Money::from_rupees(10_000)
            } else {
                Money::from_rupees(10_000_000_000)
            };
            table.recorded(
                key,
                Entry::Measured {
                    per_lot,
                    observed_at_ms: 1,
                },
            )
        });
    let budget = generous_budget();
    let committed = Reservations::default();
    let headroom = Headroom::of(&budget, &committed);
    let read = MarginRead {
        table: &table,
        now_ms: 1,
        stale_ms: None,
        lots: 1,
        pad_percent: Some(100),
    };

    let gate = WindowGate::of(
        &plan.windows[0],
        &snapshot.underlyings[0],
        &read,
        &headroom,
        &directions,
        ProductKind::Margin,
    );

    assert_eq!(
        gate.verdict(Some(1), Direction::Long),
        Ok(Money::from_rupees(10_000))
    );
    assert_eq!(
        gate.verdict(Some(2), Direction::Short),
        Err(Blocked::InsufficientHeadroom)
    );
    assert_eq!(
        gate.verdict(Some(3), Direction::Long),
        Err(Blocked::MarginPending)
    );
    assert_eq!(
        gate.verdict(None, Direction::Long),
        Err(Blocked::MarginUnknown),
        "a span off the strike grid has no width, so it cannot be margined"
    );
}
