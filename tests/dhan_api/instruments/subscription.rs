use super::*;
use crate::dhan_api::instruments::master::{OptionContract, OptionType, SpotRow};

const AS_OF: &str = "2026-09-15";
const NEXT_DAY: &str = "2026-09-16";

fn option(
    segment: ExchangeSegment,
    symbol: &str,
    expiry: &str,
    strike: i64,
    option_type: OptionType,
    kind: ChainKind,
    security_id: &str,
) -> OptionContract {
    OptionContract {
        segment,
        security_id: security_id.into(),
        underlying_symbol: symbol.into(),
        underlying_security_id: String::new(),
        expiry: expiry.into(),
        strike_units: strike,
        option_type,
        lot_size: 50,
        tick_size_units: 5_000,
        freeze_quantity: 100_000,
        kind,
    }
}

fn spot(
    segment: ExchangeSegment,
    exchange_id: &str,
    symbol: &str,
    security_id: &str,
    kind: SpotKind,
) -> SpotRow {
    SpotRow {
        segment,
        security_id: security_id.into(),
        exchange_id: exchange_id.into(),
        underlying_symbol: symbol.into(),
        symbol_name: symbol.into(),
        series: "EQ".into(),
        kind,
    }
}

fn master(options: Vec<OptionContract>, spots: Vec<SpotRow>) -> InstrumentMaster {
    InstrumentMaster {
        options,
        spots,
        report: Default::default(),
    }
}

fn nifty_spot() -> SpotRow {
    spot(ExchangeSegment::IdxI, "NSE", "NIFTY", "13", SpotKind::Index)
}

fn ids(pool: &Pool) -> Vec<&str> {
    pool.instruments
        .iter()
        .map(|s| s.security_id.as_str())
        .collect()
}

fn ladder_ids(catalog: &Catalog) -> Vec<&str> {
    let mut ids = Vec::new();
    for ladder in catalog.ladders.values() {
        for strike in ladder.strikes() {
            if let Some((call, put)) = ladder.pair_at(*strike) {
                ids.push(call);
                ids.push(put);
            }
        }
    }
    ids.sort_unstable();
    ids
}

fn ladder_expiries(catalog: &Catalog) -> Vec<(&str, &str)> {
    catalog
        .ladders
        .iter()
        .map(|(key, ladder)| (key.symbol.as_str(), ladder.expiry.as_str()))
        .collect()
}

#[test]
fn messages_never_exceed_the_hundred_instrument_limit_and_lose_nothing() {
    let mut options = Vec::new();
    let mut spots = Vec::new();
    for index in 0..250u32 {
        let symbol = format!("IDX{index:03}");
        options.push(option(
            ExchangeSegment::NseFno,
            &symbol,
            "2026-09-29",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            &format!("{}", 100_000 + index),
        ));
        spots.push(spot(
            ExchangeSegment::IdxI,
            "NSE",
            &symbol,
            &format!("{}", 200_000 + index),
            SpotKind::Index,
        ));
    }

    let catalog = build_catalog(&master(options, spots), AS_OF, 1, &Holidays::none()).unwrap();

    assert_eq!(catalog.spot.len(), 250);
    assert_eq!(catalog.spot.message_count(), 3);

    let sizes: Vec<usize> = catalog.spot.messages().map(<[_]>::len).collect();
    assert_eq!(sizes, vec![100, 100, 50]);
    for message in catalog.spot.messages() {
        assert!(message.len() <= MAX_PER_MESSAGE);
    }

    let flattened: Vec<&Subscription> = catalog.spot.messages().flatten().collect();
    assert_eq!(flattened.len(), catalog.spot.instruments.len());
    assert!(
        flattened
            .iter()
            .zip(&catalog.spot.instruments)
            .all(|(left, right)| *left == right)
    );
}

#[test]
fn the_earliest_admissible_expiry_is_taken_while_a_stock_spot_is_still_taken() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            NEXT_DAY,
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "35070",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            NEXT_DAY,
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "35071",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-01",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "34000",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-01",
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "34001",
        ),
        option(
            ExchangeSegment::NseFno,
            "RELIANCE",
            "2026-09-29",
            140_000_000,
            OptionType::Call,
            ChainKind::Stock,
            "49081",
        ),
    ];
    let spots = vec![
        nifty_spot(),
        spot(
            ExchangeSegment::NseEq,
            "NSE",
            "RELIANCE",
            "2885",
            SpotKind::Equity,
        ),
    ];

    let catalog = build_catalog(&master(options, spots), AS_OF, 1, &Holidays::none()).unwrap();

    assert_eq!(
        ladder_expiries(&catalog),
        vec![("NIFTY", NEXT_DAY)],
        "the earliest expiry at or past the minimum days to expiry stays, a past expiry goes"
    );
    assert_eq!(
        ladder_ids(&catalog),
        vec!["35070", "35071"],
        "the expired pair must contribute no legs"
    );

    let spot_ids = ids(&catalog.spot);
    assert!(spot_ids.contains(&"13"), "index spot must be subscribed");
    assert!(
        spot_ids.contains(&"2885"),
        "an F&O stock spot is taken even when its chain yields no pair"
    );
    assert_eq!(catalog.report.index_underlyings, 1);
    assert_eq!(catalog.report.stock_underlyings, 1);
    assert_eq!(catalog.report.spot_index, 1);
    assert_eq!(catalog.report.spot_equity, 1);
}

#[test]
fn a_chain_expiring_on_the_trading_day_is_skipped_for_the_next_one() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            AS_OF,
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "35070",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            AS_OF,
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "35071",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            NEXT_DAY,
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "36070",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            NEXT_DAY,
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "36071",
        ),
    ];

    let catalog = build_catalog(
        &master(options, vec![nifty_spot()]),
        AS_OF,
        1,
        &Holidays::none(),
    )
    .unwrap();

    assert_eq!(
        ladder_expiries(&catalog),
        vec![("NIFTY", NEXT_DAY)],
        "a box entered on a same-day expiry settles hours later, so that chain is never \
         taken as the front"
    );
    assert_eq!(ladder_ids(&catalog), vec!["36070", "36071"]);
    assert_eq!(catalog.report.earliest_expiry, NEXT_DAY);
}

#[test]
fn only_the_front_expiry_is_subscribed_per_underlying() {
    let mut options = Vec::new();
    for (expiry, tag) in [
        ("2026-09-22", "nifty-front"),
        ("2026-09-29", "nifty-back"),
        ("2026-10-27", "nifty-far"),
    ] {
        options.push(option(
            ExchangeSegment::NseFno,
            "NIFTY",
            expiry,
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            &format!("{tag}-ce"),
        ));
        options.push(option(
            ExchangeSegment::NseFno,
            "NIFTY",
            expiry,
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            &format!("{tag}-pe"),
        ));
    }
    for (expiry, tag) in [
        ("2026-09-29", "banknifty-front"),
        ("2026-10-27", "banknifty-back"),
    ] {
        options.push(option(
            ExchangeSegment::NseFno,
            "BANKNIFTY",
            expiry,
            5_600_000_000,
            OptionType::Call,
            ChainKind::Index,
            &format!("{tag}-ce"),
        ));
        options.push(option(
            ExchangeSegment::NseFno,
            "BANKNIFTY",
            expiry,
            5_600_000_000,
            OptionType::Put,
            ChainKind::Index,
            &format!("{tag}-pe"),
        ));
    }
    let spots = vec![
        nifty_spot(),
        spot(
            ExchangeSegment::IdxI,
            "NSE",
            "BANKNIFTY",
            "25",
            SpotKind::Index,
        ),
    ];

    let catalog = build_catalog(&master(options, spots), AS_OF, 1, &Holidays::none()).unwrap();

    assert_eq!(
        ladder_expiries(&catalog),
        vec![("BANKNIFTY", "2026-09-29"), ("NIFTY", "2026-09-22")],
        "front expiry differs per underlying and ladders sort by symbol"
    );
    assert_eq!(
        ladder_ids(&catalog),
        vec![
            "banknifty-front-ce",
            "banknifty-front-pe",
            "nifty-front-ce",
            "nifty-front-pe"
        ],
        "only the front expiry contributes legs"
    );
}

#[test]
fn only_nse_is_subscribed_so_bse_and_mcx_never_appear() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-22",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "nse-keep-ce",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-22",
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "nse-keep-pe",
        ),
        option(
            ExchangeSegment::BseFno,
            "SENSEX",
            "2026-09-17",
            8_460_000_000,
            OptionType::Put,
            ChainKind::Index,
            "bse-drop",
        ),
        option(
            ExchangeSegment::BseFno,
            "SENSEX50",
            "2026-09-24",
            2_680_000_000,
            OptionType::Call,
            ChainKind::Index,
            "bse50-drop",
        ),
        option(
            ExchangeSegment::McxComm,
            "MCXBULLDEX",
            "2026-09-25",
            3_280_000_000,
            OptionType::Call,
            ChainKind::Index,
            "mcx-drop",
        ),
    ];
    let spots = vec![
        nifty_spot(),
        spot(
            ExchangeSegment::IdxI,
            "BSE",
            "SENSEX",
            "51",
            SpotKind::Index,
        ),
        spot(
            ExchangeSegment::IdxI,
            "MCX",
            "MCXBULLDEX",
            "999",
            SpotKind::Index,
        ),
    ];

    let catalog = build_catalog(&master(options, spots), AS_OF, 1, &Holidays::none()).unwrap();

    assert_eq!(ladder_ids(&catalog), vec!["nse-keep-ce", "nse-keep-pe"]);
    assert_eq!(
        ids(&catalog.spot),
        vec!["13"],
        "a non-NSE underlying contributes neither an option nor a spot"
    );
    assert_eq!(catalog.report.index_underlyings, 1);
    assert_eq!(catalog.report.stock_underlyings, 0);
}

#[test]
fn spot_is_never_subscribed_for_an_underlying_with_no_option_chain() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-29",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "nifty-ce",
        ),
        option(
            ExchangeSegment::NseFno,
            "RELIANCE",
            "2026-09-29",
            140_000_000,
            OptionType::Call,
            ChainKind::Stock,
            "reliance-ce",
        ),
    ];
    let spots = vec![
        nifty_spot(),
        spot(
            ExchangeSegment::NseEq,
            "NSE",
            "RELIANCE",
            "2885",
            SpotKind::Equity,
        ),
        spot(
            ExchangeSegment::IdxI,
            "BSE",
            "SENSEX",
            "51",
            SpotKind::Index,
        ),
        spot(
            ExchangeSegment::NseEq,
            "NSE",
            "TCS",
            "11536",
            SpotKind::Equity,
        ),
        spot(
            ExchangeSegment::NseEq,
            "NSE",
            "SOMESMALLCAP",
            "99999",
            SpotKind::Equity,
        ),
    ];

    let catalog = build_catalog(&master(options, spots), AS_OF, 1, &Holidays::none()).unwrap();
    let subscribed = ids(&catalog.spot);

    assert_eq!(
        subscribed.len(),
        2,
        "only underlyings that carry an option chain earn a spot subscription"
    );
    assert!(subscribed.contains(&"13"), "NIFTY has a chain");
    assert!(subscribed.contains(&"2885"), "RELIANCE has a chain");
    assert!(!subscribed.contains(&"51"), "SENSEX has no chain here");
    assert!(!subscribed.contains(&"11536"), "TCS has no chain here");
    assert!(
        !subscribed.contains(&"99999"),
        "a non-F&O equity must never appear"
    );
    assert_eq!(catalog.report.spot_index, 1);
    assert_eq!(catalog.report.spot_equity, 1);
}

#[test]
fn a_chain_with_no_spot_instrument_is_dropped_entirely() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-22",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "nifty-ce",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-22",
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "nifty-pe",
        ),
        option(
            ExchangeSegment::NseFno,
            "ORPHANIDX",
            "2026-09-29",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "fpi-ce",
        ),
        option(
            ExchangeSegment::NseFno,
            "ORPHANIDX",
            "2026-09-29",
            2_400_000_000,
            OptionType::Put,
            ChainKind::Index,
            "fpi-pe",
        ),
    ];

    let catalog = build_catalog(
        &master(options, vec![nifty_spot()]),
        AS_OF,
        1,
        &Holidays::none(),
    )
    .unwrap();

    assert_eq!(
        ladder_ids(&catalog),
        vec!["nifty-ce", "nifty-pe"],
        "an underlying with no spot instrument must contribute no legs, and the paired chain \
         beside it proves pairing was not what excluded it"
    );
    assert_eq!(ids(&catalog.spot), vec!["13"]);
    assert_eq!(
        catalog.report.index_underlyings, 1,
        "underlying counts must exclude the dropped chain"
    );

    let dropped: Vec<&str> = catalog
        .report
        .unresolved
        .iter()
        .map(|key| key.symbol.as_str())
        .collect();
    assert_eq!(
        dropped,
        vec!["ORPHANIDX"],
        "a dropped underlying must be reported, never dropped silently"
    );
}

fn spot_in_series(symbol: &str, security_id: &str, series: &str, display: &str) -> SpotRow {
    SpotRow {
        segment: ExchangeSegment::NseEq,
        security_id: security_id.into(),
        exchange_id: "NSE".into(),
        underlying_symbol: symbol.into(),
        symbol_name: display.into(),
        series: series.into(),
        kind: SpotKind::Equity,
    }
}

fn nifty_option(security_id: &str, option_type: OptionType) -> OptionContract {
    option(
        ExchangeSegment::NseFno,
        "NIFTY",
        "2026-09-29",
        25_000 * 100_000,
        option_type,
        ChainKind::Index,
        security_id,
    )
}

fn chola_option(security_id: &str, option_type: OptionType, underlying: &str) -> OptionContract {
    OptionContract {
        segment: ExchangeSegment::NseFno,
        security_id: security_id.into(),
        underlying_symbol: "CHOLAFIN".into(),
        underlying_security_id: underlying.into(),
        expiry: "2026-09-29".into(),
        strike_units: 1_000 * 100_000,
        option_type,
        lot_size: 50,
        tick_size_units: 5_000,
        freeze_quantity: 100_000,
        kind: ChainKind::Stock,
    }
}

#[test]
fn the_underlying_security_id_on_the_option_row_picks_the_spot() {
    let catalog = build_catalog(
        &master(
            vec![
                chola_option("70001", OptionType::Call, "685"),
                chola_option("70002", OptionType::Put, "685"),
                nifty_option("80001", OptionType::Call),
                nifty_option("80002", OptionType::Put),
            ],
            vec![
                spot_in_series("CHOLAFIN", "19257", "D1", "CHOLAMANDALAM IN & FIN CO"),
                spot_in_series("CHOLAFIN", "685", "EQ", "CHOLAMANDALAM IN & FIN CO"),
                nifty_spot(),
            ],
        ),
        AS_OF,
        1,
        &Holidays::none(),
    )
    .unwrap();

    let resolved = ids(&catalog.spot);
    assert!(
        resolved.contains(&"685"),
        "both rows carry the same name, so only the option row's underlying id separates them"
    );
    assert!(
        !resolved.contains(&"19257"),
        "19257 is the D1 debenture listing and Dhan quotes it at zero forever"
    );
}

#[test]
fn a_debt_series_twin_never_wins_when_the_underlying_id_is_absent() {
    let catalog = build_catalog(
        &master(
            vec![
                chola_option("70001", OptionType::Call, ""),
                chola_option("70002", OptionType::Put, ""),
                nifty_option("80001", OptionType::Call),
                nifty_option("80002", OptionType::Put),
            ],
            vec![
                spot_in_series("CHOLAFIN", "19257", "D1", "CHOLAMANDALAM IN & FIN CO"),
                spot_in_series("CHOLAFIN", "685", "EQ", "CHOLAMANDALAM IN & FIN CO"),
                nifty_spot(),
            ],
        ),
        AS_OF,
        1,
        &Holidays::none(),
    )
    .unwrap();

    let resolved = ids(&catalog.spot);
    assert!(
        resolved.contains(&"685"),
        "a D1 debenture quotes zero forever, so the EQ series must win the fallback too"
    );
    assert!(!resolved.contains(&"19257"));
}

#[test]
fn an_excluded_underlying_never_enters_the_universe_nor_the_dropped_list() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTYFPI",
            "2026-09-29",
            25_000 * 100_000,
            OptionType::Call,
            ChainKind::Index,
            "excluded-ce",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTYFPI",
            "2026-09-29",
            25_000 * 100_000,
            OptionType::Put,
            ChainKind::Index,
            "excluded-pe",
        ),
        nifty_option("80001", OptionType::Call),
        nifty_option("80002", OptionType::Put),
    ];

    let catalog = build_catalog(
        &master(options, vec![nifty_spot()]),
        AS_OF,
        1,
        &Holidays::none(),
    )
    .unwrap();

    assert!(
        !ladder_ids(&catalog).contains(&"excluded-ce"),
        "an excluded underlying must contribute no legs"
    );
    assert!(
        catalog.report.unresolved.is_empty(),
        "an exclusion is a decision, not a resolution failure, so it must not be reported as one"
    );
    assert!(!catalog.ladders.keys().any(|key| key.symbol == "NIFTYFPI"));
}

#[test]
fn the_expiry_horizon_counts_trading_days_and_skips_weekends_and_holidays() {
    let none = Holidays::none();
    let friday = "2026-09-18";
    let monday = clock::day_number_of("2026-09-21").unwrap();
    let holidays = Holidays::from_day_numbers([monday]);

    assert_eq!(earliest_expiry(AS_OF, 1, &none).unwrap(), NEXT_DAY);
    assert_eq!(earliest_expiry(friday, 1, &none).unwrap(), "2026-09-21");
    assert_eq!(earliest_expiry(friday, 2, &none).unwrap(), "2026-09-22");
    assert_eq!(earliest_expiry(friday, 1, &holidays).unwrap(), "2026-09-22");
    assert_eq!(earliest_expiry(friday, 2, &holidays).unwrap(), "2026-09-23");
}

#[test]
fn a_front_expiry_inside_the_horizon_gives_way_to_the_next_series() {
    let leg = |expiry: &str, option_type, id: &str| {
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            expiry,
            2_400_000_000,
            option_type,
            ChainKind::Index,
            id,
        )
    };
    let options = vec![
        leg(NEXT_DAY, OptionType::Call, "36070"),
        leg(NEXT_DAY, OptionType::Put, "36071"),
        leg("2026-09-22", OptionType::Call, "36170"),
        leg("2026-09-22", OptionType::Put, "36171"),
    ];

    let one_day = build_catalog(
        &master(options.clone(), vec![nifty_spot()]),
        AS_OF,
        1,
        &Holidays::none(),
    )
    .unwrap();
    let two_days = build_catalog(
        &master(options, vec![nifty_spot()]),
        AS_OF,
        2,
        &Holidays::none(),
    )
    .unwrap();

    assert_eq!(ladder_expiries(&one_day), vec![("NIFTY", NEXT_DAY)]);
    assert_eq!(ladder_expiries(&two_days), vec![("NIFTY", "2026-09-22")]);
    assert_eq!(two_days.report.earliest_expiry, "2026-09-17");
    assert_eq!(two_days.report.min_days_to_expiry, 2);
}

#[test]
fn a_held_contract_outside_the_horizon_is_retained_and_a_vanished_one_is_named() {
    let leg = |expiry: &str, option_type, id: &str| {
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            expiry,
            2_400_000_000,
            option_type,
            ChainKind::Index,
            id,
        )
    };
    let options = vec![
        leg(AS_OF, OptionType::Call, "36060"),
        leg(AS_OF, OptionType::Put, "36061"),
        leg(NEXT_DAY, OptionType::Call, "36070"),
        leg(NEXT_DAY, OptionType::Put, "36071"),
    ];
    let master = master(options, vec![nifty_spot()]);
    let held = BTreeMap::from([
        (36_060, AS_OF.to_owned()),
        (999_999, NEXT_DAY.to_owned()),
        (888_888, "2026-09-14".to_owned()),
    ]);

    let catalog = build_catalog(&master, AS_OF, 1, &Holidays::none())
        .unwrap()
        .retaining(&master, &held);

    assert_eq!(
        ladder_expiries(&catalog),
        vec![("NIFTY", NEXT_DAY)],
        "retention prices a held box; it never widens what may be entered"
    );
    assert_eq!(
        catalog
            .held
            .iter()
            .map(|contract| contract.security_id.as_str())
            .collect::<Vec<_>>(),
        vec!["36060"]
    );
    assert_eq!(catalog.report.held_missing, vec![999_999]);
    assert_eq!(
        catalog.report.held_expired,
        vec![888_888],
        "a leg past its expiry was squared off by the broker; it is a book to reconcile, \
         not a contract the master lost"
    );
}
