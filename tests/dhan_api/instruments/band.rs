use super::*;

use crate::dhan_api::instruments::master::{OptionContract, to_strike_units};

fn contract(symbol: &str, strike: f64, option_type: OptionType, id: &str) -> OptionContract {
    OptionContract {
        segment: ExchangeSegment::NseFno,
        security_id: id.to_owned(),
        underlying_symbol: symbol.to_owned(),
        underlying_security_id: String::new(),
        expiry: "2026-09-29".to_owned(),
        strike_units: to_strike_units(strike),
        option_type,
        lot_size: 50,
        kind: ChainKind::Stock,
    }
}

fn clean_chain(symbol: &str, from: i64, to: i64, step: i64) -> Vec<OptionContract> {
    let mut rows = Vec::new();
    let mut strike = from;
    while strike <= to {
        rows.push(contract(
            symbol,
            strike as f64,
            OptionType::Call,
            &format!("{strike}C"),
        ));
        rows.push(contract(
            symbol,
            strike as f64,
            OptionType::Put,
            &format!("{strike}P"),
        ));
        strike += step;
    }
    rows
}

fn ladder(rows: &[OptionContract]) -> Ladder {
    let refs: Vec<&OptionContract> = rows.iter().collect();
    ladder_of(&refs).expect("a clean paired chain yields a ladder")
}

#[test]
fn an_unpaired_strike_never_enters_the_ladder() {
    let mut rows = clean_chain("ACME", 100, 200, 10);
    rows.push(contract("ACME", 145.0, OptionType::Call, "145C"));

    let built = ladder(&rows);

    assert!(
        !built.strikes().contains(&to_strike_units(145.0)),
        "a call with no matching put is a dead leg and must not spend a slot"
    );
    assert_eq!(built.strikes().len(), 11);
}

#[test]
fn a_parallel_ladder_from_a_corporate_action_is_rejected() {
    let mut rows = clean_chain("ULTRACEMCO", 1000, 2600, 100);
    for strike in [1060, 1160, 1260, 1360, 1460, 1560, 1660] {
        rows.push(contract(
            "ULTRACEMCO",
            strike as f64,
            OptionType::Call,
            &format!("{strike}C"),
        ));
        rows.push(contract(
            "ULTRACEMCO",
            strike as f64,
            OptionType::Put,
            &format!("{strike}P"),
        ));
    }

    let built = ladder(&rows);

    assert_eq!(built.step_units, to_strike_units(100.0));
    assert!(
        built
            .strikes()
            .iter()
            .all(|strike| strike.rem_euclid(built.step_units) == 0),
        "the adjusted ladder shares one constant remainder and must be dropped whole"
    );
    assert!(!built.strikes().contains(&to_strike_units(1060.0)));
}

#[test]
fn a_fractional_remainder_ladder_is_rejected_too() {
    let mut rows = clean_chain("HINDPETRO", 200, 400, 10);
    for strike in [230.75, 240.75, 250.75] {
        rows.push(contract(
            "HINDPETRO",
            strike,
            OptionType::Call,
            &format!("{strike}C"),
        ));
        rows.push(contract(
            "HINDPETRO",
            strike,
            OptionType::Put,
            &format!("{strike}P"),
        ));
    }

    let built = ladder(&rows);

    assert!(
        !built.strikes().contains(&to_strike_units(230.75)),
        "no exchange lists 75-paisa increments; only a ratio adjustment reaches that value"
    );
}

#[test]
fn the_adjusted_ladder_wins_when_it_outnumbers_the_clean_one() {
    let mut rows = clean_chain("SKEW", 1000, 1200, 100);
    let mut strike = 1060;
    while strike <= 1660 {
        rows.push(contract(
            "SKEW",
            strike as f64,
            OptionType::Call,
            &format!("{strike}C"),
        ));
        rows.push(contract(
            "SKEW",
            strike as f64,
            OptionType::Put,
            &format!("{strike}P"),
        ));
        strike += 100;
    }

    let built = ladder(&rows);

    assert!(
        built.strikes().contains(&to_strike_units(1060.0)),
        "keeping the largest remainder class must survive adjusted strikes outnumbering clean \
         ones, which strike % step == 0 would not"
    );
    assert!(!built.strikes().contains(&to_strike_units(1000.0)));
}

#[test]
fn atm_is_the_nearest_listed_strike_not_spot_rounded_to_a_step() {
    let mut rows = clean_chain("HOLEY", 100, 200, 10);
    rows.retain(|row| row.strike_units != to_strike_units(150.0));

    let built = ladder(&rows);

    assert_eq!(
        built.atm(to_strike_units(151.0)),
        Some(to_strike_units(160.0)),
        "rounding 151 to a 10 step gives a strike the ladder does not list"
    );
    assert_eq!(
        built.atm(to_strike_units(143.0)),
        Some(to_strike_units(140.0))
    );
}

#[test]
fn a_tie_settles_on_the_lower_strike_so_the_universe_is_deterministic() {
    let built = ladder(&clean_chain("TIE", 100, 200, 10));

    assert_eq!(
        built.atm(to_strike_units(145.0)),
        Some(to_strike_units(140.0))
    );
}

#[test]
fn the_band_is_eleven_strikes_and_twenty_two_legs_centred_on_atm() {
    let built = ladder(&clean_chain("WIDE", 100, 1000, 10));

    let strikes = built.band(to_strike_units(500.0), STRIKES_PER_SIDE);
    assert_eq!(strikes.len(), 11);
    assert_eq!(strikes.first().copied(), Some(to_strike_units(450.0)));
    assert_eq!(strikes[STRIKES_PER_SIDE], to_strike_units(500.0));
    assert_eq!(strikes.last().copied(), Some(to_strike_units(550.0)));

    let legs = built.legs(to_strike_units(500.0), STRIKES_PER_SIDE);
    assert_eq!(
        legs.len(),
        22,
        "each strike contributes both a call and a put"
    );
}

#[test]
fn a_band_at_the_ladder_edge_truncates_rather_than_sliding_off_centre() {
    let built = ladder(&clean_chain("EDGE", 100, 200, 10));

    let strikes = built.band(to_strike_units(100.0), STRIKES_PER_SIDE);
    assert_eq!(
        strikes.first().copied(),
        Some(to_strike_units(100.0)),
        "sliding the window to keep eleven would put ATM off centre, and a box needs strikes \
         either side of it"
    );
    assert_eq!(strikes.len(), 6);
}

#[test]
fn an_unpriced_chain_contributes_nothing_and_is_named() {
    let priced = UnderlyingKey::new(ExchangeSegment::NseFno, "PRICED");
    let dark = UnderlyingKey::new(ExchangeSegment::NseFno, "DARK");
    let mut chains = BTreeMap::new();
    chains.insert(
        priced.clone(),
        ladder(&clean_chain("PRICED", 100, 1000, 10)),
    );
    chains.insert(dark.clone(), ladder(&clean_chain("DARK", 100, 1000, 10)));

    let mut prices = BTreeMap::new();
    prices.insert(priced, to_strike_units(500.0));

    let (instruments, report) = option_universe(&chains, &prices, STRIKES_PER_SIDE);

    assert_eq!(instruments.len(), 22);
    assert_eq!(report.chains, 2);
    assert_eq!(report.priced, 1);
    assert_eq!(report.unpriced, vec![dark]);
    assert!(report.short.is_empty());
}
