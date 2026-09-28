use super::*;
use crate::box_arbitrage::margin::admission::Reservations;
use crate::box_arbitrage::margin::table::{Entry, MarginTable, key_space};
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::support::{box_ladder, generous_budget, planned, snapshot_with};

#[test]
fn only_a_box_with_its_own_measured_affordable_key_reaches_the_watcher() {
    let snapshot = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&snapshot, ScanBand::Three);
    let plan = selector.plan().expect("a plan");
    let directions = [Direction::Long, Direction::Short];
    let window = &plan.windows[0];
    let strike = |at: usize| window.strikes[at].strike_units;
    let (cheap, dear, unmeasured) = (
        (strike(2), strike(3)),
        (strike(2), strike(4)),
        (strike(3), strike(4)),
    );
    let table = key_space(&snapshot, plan, &directions, ProductKind::Margin)
        .into_iter()
        .filter(|(key, _)| {
            let pair = (key.lower_strike_units, key.upper_strike_units);
            pair == cheap || pair == dear
        })
        .fold(MarginTable::default(), |table, (key, _)| {
            let per_lot = if (key.lower_strike_units, key.upper_strike_units) == cheap {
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
        held: &[],
        hold_ms: None,
    };

    let gate = WindowGate::of(
        &plan.windows[0],
        &snapshot.underlyings[0],
        &read,
        &headroom,
        &directions,
        ProductKind::Margin,
        75,
    );

    assert_eq!(
        gate.verdict(cheap.0, cheap.1, Direction::Long),
        Ok(Money::from_rupees(10_000))
    );
    assert_eq!(
        gate.verdict(dear.0, dear.1, Direction::Short),
        Err(Blocked::InsufficientHeadroom)
    );
    assert_eq!(
        gate.verdict(unmeasured.0, unmeasured.1, Direction::Long),
        Err(Blocked::MarginPending),
        "a box one strike over is its own key and is not borrowed from its neighbour"
    );
    assert_eq!(
        gate.verdict(strike(0), strike(0) + 1, Direction::Long),
        Err(Blocked::MarginUnknown),
        "a box outside the selector's window has no key at all"
    );
}
