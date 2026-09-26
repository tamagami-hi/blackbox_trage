use super::*;

use std::sync::Arc;

use crate::box_arbitrage::strategy::box_math::Direction;

fn found(symbol: &str, qualified: usize, net_rupees: i64, lower: i64) -> Detection {
    Detection {
        symbol: Arc::from(symbol),
        expiry: Arc::from("2026-09-30"),
        qualified,
        best_net: Money::from_rupees(net_rupees),
        lower_strike_units: lower,
        upper_strike_units: lower + 10_000_000,
        direction: Direction::Long,
    }
}

#[test]
fn an_underlying_keeps_its_best_net_and_counts_every_pass_it_was_seen() {
    let mut ledger = Ledger::default();
    ledger.absorb(&[found("NIFTY", 3, 150, 2_400_000_000)], 1_000);
    ledger.absorb(&[found("NIFTY", 1, 900, 2_410_000_000)], 2_000);
    let view = ledger.absorb(&[found("NIFTY", 2, 400, 2_400_000_000)], 3_000);

    assert_eq!(view.underlyings, 1);
    let row = &view.rows[0];
    assert_eq!(row.detections, 3);
    assert_eq!(
        row.qualified_last, 2,
        "the latest pass's count, not a running total"
    );
    assert_eq!(row.best_net, "900.00");
    assert_eq!(row.last_net, "400.00");
    assert!(row.best_box.starts_with("24100.00/"), "{}", row.best_box);
    assert_eq!((row.first_seen_ms, row.last_seen_ms), (1_000, 3_000));
    assert!(row.in_latest_pass);
}

#[test]
fn the_most_recently_seen_leads_and_an_absent_underlying_is_not_current() {
    let mut ledger = Ledger::default();
    ledger.absorb(&[found("BANKNIFTY", 1, 200, 5_000_000_000)], 1_000);
    let view = ledger.absorb(&[found("RELIANCE", 1, 120, 280_000_000)], 2_000);

    assert_eq!(view.rows[0].symbol, "RELIANCE");
    assert!(view.rows[0].in_latest_pass);
    assert!(
        !view.rows[1].in_latest_pass,
        "seen earlier, not in the latest pass"
    );

    ledger.clear();
    assert_eq!(
        ledger.absorb(&[], 3_000).underlyings,
        0,
        "the reset clears the session"
    );
}
