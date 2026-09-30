use super::*;

use crate::box_arbitrage::universe::band::FALLBACK_STRIKES_PER_SIDE;
use crate::box_arbitrage::universe::fixtures;
use crate::server::state::EventKind;

fn loaded(chains: usize) -> (EngineState, DayUniverse, Prices) {
    let engine = EngineState::new();
    let catalog = fixtures::catalog(chains);
    let prices = fixtures::prices_at_the_middle_strike(&catalog);
    engine.set_catalog(fixtures::AS_OF, &catalog);
    let mut universe = DayUniverse::default();
    universe.load(fixtures::AS_OF, catalog);
    (engine, universe, prices)
}

#[test]
fn a_failed_spot_poll_is_polled_again_and_the_retry_builds_the_universe() {
    let (engine, mut universe, prices) = loaded(218);

    let failed = universe.settle(
        &engine,
        Err(anyhow::anyhow!("HTTP 503 from /marketfeed/ltp")),
    );

    assert!(failed.is_err());
    assert!(
        universe.awaiting_band().is_some(),
        "one failed morning poll must leave the band to the next cycle, not spend the day"
    );
    assert!(universe.refused().is_none());

    universe
        .settle(&engine, Ok(prices))
        .expect("the retry prices the spots and builds the band");

    assert_eq!(
        universe.market_mut().map(|market| market.contracts()),
        Some(4_796)
    );
    assert!(universe.awaiting_band().is_none());
    assert!(
        universe.loaded_for(fixtures::AS_OF),
        "the retry re-ran the poll and the band, not the download"
    );
}

#[test]
fn a_narrowed_day_is_built_at_four_and_says_so_in_the_events_and_on_the_console() {
    let (engine, mut universe, prices) = loaded(228);

    universe
        .settle(&engine, Ok(prices))
        .expect("228 chains fit one connection at ATM ±4");

    assert_eq!(
        universe
            .market_mut()
            .map(|market| (market.per_side(), market.contracts())),
        Some((FALLBACK_STRIKES_PER_SIDE, 4_104))
    );
    assert!(
        universe
            .narrowed()
            .is_some_and(|(_, per_side)| per_side == 4)
    );
    let snapshot = engine.snapshot();
    let catalog = snapshot.catalog.as_ref().expect("the catalog is published");
    assert_eq!(
        (catalog.strikes_per_side, catalog.planned_total),
        (4, 4_104),
        "the console shows the day's band, not the plan's five"
    );
    assert!(
        snapshot.events.iter().any(|event| {
            event.kind == EventKind::Problem && event.text.contains("today's band is ATM ±4")
        }),
        "a narrowed day is a problem the operator is told about, not a quiet change"
    );
}

#[test]
fn a_universe_over_at_four_stays_refused_for_the_day_until_a_reset() {
    let (engine, mut universe, prices) = loaded(278);

    let refused = universe
        .settle(&engine, Ok(prices))
        .expect_err("5,004 at ATM ±4 does not fit one connection");

    assert!(refused.contains("still 5004 instruments"), "{refused}");
    assert!(
        universe.awaiting_band().is_none(),
        "a final refusal is not polled and alerted again every cycle"
    );
    assert_eq!(universe.refused(), Some(refused.as_str()));
    assert!(universe.market_mut().is_none());

    universe.reset();

    assert!(!universe.loaded_for(fixtures::AS_OF));
    assert!(universe.refused().is_none());
}
