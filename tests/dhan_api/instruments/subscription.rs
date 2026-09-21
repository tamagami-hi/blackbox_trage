use super::*;
use crate::dhan_api::instruments::master::{OptionType, SpotRow};

const AS_OF: &str = "2026-09-15";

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

#[test]
fn messages_never_exceed_the_hundred_instrument_limit_and_lose_nothing() {
    let mut options = Vec::new();
    for index in 0..250u32 {
        options.push(option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-29",
            i64::from(index) * 5_000_000,
            if index % 2 == 0 {
                OptionType::Call
            } else {
                OptionType::Put
            },
            ChainKind::Index,
            &format!("{}", 100_000 + index),
        ));
    }

    let catalog = build_catalog(&master(options, vec![nifty_spot()]), AS_OF).unwrap();

    assert_eq!(catalog.index_options.len(), 250);
    assert_eq!(catalog.index_options.message_count(), 3);

    let sizes: Vec<usize> = catalog.index_options.messages().map(<[_]>::len).collect();
    assert_eq!(sizes, vec![100, 100, 50]);
    for message in catalog.index_options.messages() {
        assert!(message.len() <= MAX_PER_MESSAGE);
    }

    let flattened: Vec<&Subscription> = catalog.index_options.messages().flatten().collect();
    assert_eq!(flattened.len(), catalog.index_options.instruments.len());
    assert!(
        flattened
            .iter()
            .zip(&catalog.index_options.instruments)
            .all(|(left, right)| *left == right)
    );
}

#[test]
fn index_pool_excludes_stock_options_and_expired_contracts() {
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
            "2026-09-01",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "34000",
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

    let catalog = build_catalog(&master(options, spots), AS_OF).unwrap();

    assert_eq!(
        ids(&catalog.index_options),
        vec!["35070"],
        "expiry equal to as_of stays, a past expiry goes"
    );
    assert!(
        !ids(&catalog.index_options).contains(&"49081"),
        "a stock option leaked into the index pool"
    );

    let spot_ids = ids(&catalog.spot);
    assert!(spot_ids.contains(&"13"), "index spot must be subscribed");
    assert!(
        spot_ids.contains(&"2885"),
        "F&O stock spot must be subscribed even though its options are not"
    );
    assert_eq!(catalog.report.index_underlyings, 1);
    assert_eq!(catalog.report.stock_underlyings, 1);
    assert_eq!(catalog.report.spot_index, 1);
    assert_eq!(catalog.report.spot_equity, 1);
}

#[test]
fn only_the_front_expiry_is_subscribed_per_underlying() {
    let options = vec![
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-22",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "nifty-front",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-09-29",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "nifty-back",
        ),
        option(
            ExchangeSegment::NseFno,
            "NIFTY",
            "2026-10-27",
            2_400_000_000,
            OptionType::Call,
            ChainKind::Index,
            "nifty-far",
        ),
        option(
            ExchangeSegment::NseFno,
            "BANKNIFTY",
            "2026-09-29",
            5_600_000_000,
            OptionType::Put,
            ChainKind::Index,
            "banknifty-front",
        ),
        option(
            ExchangeSegment::NseFno,
            "BANKNIFTY",
            "2026-10-27",
            5_600_000_000,
            OptionType::Put,
            ChainKind::Index,
            "banknifty-back",
        ),
    ];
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

    let catalog = build_catalog(&master(options, spots), AS_OF).unwrap();
    let selected = ids(&catalog.index_options);

    assert_eq!(selected.len(), 2, "one front expiry per underlying");
    assert!(selected.contains(&"nifty-front"));
    assert!(selected.contains(&"banknifty-front"));
    assert!(!selected.contains(&"nifty-back"));
    assert!(!selected.contains(&"nifty-far"));
    assert!(!selected.contains(&"banknifty-back"));

    let chains = &catalog.report.index_chains;
    let listed: Vec<(&str, &str)> = chains
        .iter()
        .map(|c| (c.underlying.symbol.as_str(), c.expiry.as_str()))
        .collect();
    assert_eq!(
        listed,
        vec![("BANKNIFTY", "2026-09-29"), ("NIFTY", "2026-09-22")],
        "front expiry differs per underlying and chains sort by symbol"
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
            "nse-keep",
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

    let catalog = build_catalog(&master(options, spots), AS_OF).unwrap();

    assert_eq!(ids(&catalog.index_options), vec!["nse-keep"]);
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

    let catalog = build_catalog(&master(options, spots), AS_OF).unwrap();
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

    let catalog = build_catalog(&master(options, vec![nifty_spot()]), AS_OF).unwrap();

    assert_eq!(
        ids(&catalog.index_options),
        vec!["nifty-ce"],
        "an underlying with no spot instrument must contribute no option contracts"
    );
    assert_eq!(ids(&catalog.spot), vec!["13"]);
    assert_eq!(
        catalog.report.index_chains.len(),
        1,
        "the dropped underlying must not appear as a chain"
    );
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

    let catalog = build_catalog(&master(options, vec![nifty_spot()]), AS_OF).unwrap();

    assert!(
        !ids(&catalog.index_options).contains(&"excluded-ce"),
        "an excluded underlying must contribute no option contracts"
    );
    assert!(
        catalog.report.unresolved.is_empty(),
        "an exclusion is a decision, not a resolution failure, so it must not be reported as one"
    );
    assert_eq!(
        catalog.report.index_chains.len(),
        1,
        "the excluded underlying must not appear as a chain"
    );
    assert!(!catalog.ladders.keys().any(|key| key.symbol == "NIFTYFPI"));
}
