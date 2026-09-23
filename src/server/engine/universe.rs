use std::collections::BTreeMap;

use anyhow::Result;

use crate::dhan_api::dhan_oauth::DhanCredentials;
use crate::dhan_api::dhan_rest_polls;
use crate::dhan_api::instrument_dl::download_instrument_master;
use crate::dhan_api::instruments::band;
use crate::dhan_api::instruments::subscription::{
    MAX_PER_CONNECTION, MAX_PER_MESSAGE, Subscription,
};
use crate::dhan_api::instruments::{Catalog, build_catalog, load_instrument_master};
use crate::dhan_api::pacing::Pacer;
use crate::market_data::MarketState;
use crate::pipeline::Stage;
use crate::server::state::{EngineState, EventKind};
use crate::telegram::{Severity, notify};

pub(super) async fn build_option_universe(
    engine: &EngineState,
    credentials: &DhanCredentials,
    catalog: &Catalog,
    pacer: &Pacer,
) -> Option<MarketState> {
    engine.stage_begin(Stage::SpotPrices);
    engine.record_rest_call();
    engine.record_quote_call();
    let prices = match dhan_rest_polls::last_prices_with_retry(
        &credentials.client_id,
        &credentials.access_token,
        &catalog.spot.instruments,
        pacer,
    )
    .await
    {
        Ok(prices) => prices,
        Err(error) => {
            let detail = format!("{error:#}");
            engine.stage_failed(Stage::SpotPrices, detail.clone());
            engine.stage_blocked(Stage::AtmBand, "no spot prices, so ATM cannot be centred");
            engine.stage_blocked(
                Stage::OptionSubscribe,
                "no option universe was built, so there is nothing to subscribe",
            );
            eprintln!("Spot price poll failed: {detail}");
            notify(
                Severity::Problem,
                format!("the spot price poll failed, so no option universe was built: {detail}"),
            );
            return None;
        }
    };
    engine.stage_done(
        Stage::SpotPrices,
        format!(
            "{} of {} priced in one REST poll",
            prices.units.len(),
            prices.requested
        ),
    );
    if !prices.missing.is_empty() {
        engine.note(
            EventKind::Catalog,
            format!(
                "{} spot(s) returned no price, so their chains are left out of the band",
                prices.missing.len()
            ),
        );
    }

    engine.stage_begin(Stage::AtmBand);
    let by_chain: BTreeMap<_, _> = catalog
        .spots
        .iter()
        .filter_map(|(key, spot)| {
            let probe = Subscription {
                segment: spot.segment,
                security_id: spot.security_id.clone(),
            };
            prices.units.get(&probe).map(|units| (key.clone(), *units))
        })
        .collect();

    let (market, report) = MarketState::build(
        &catalog.ladders,
        &catalog.spots,
        &by_chain,
        band::STRIKES_PER_SIDE,
    );
    let legs = market.contracts();
    if legs == 0 {
        let detail = "no option legs came out of the band".to_owned();
        engine.stage_failed(Stage::AtmBand, detail.clone());
        engine.stage_blocked(
            Stage::OptionSubscribe,
            "the band produced no legs, so there is nothing to subscribe",
        );
        notify(Severity::Problem, detail);
        return None;
    }

    let spots = market.spot_subscriptions().len();
    let total = spots + legs;
    let messages = spots.div_ceil(MAX_PER_MESSAGE) + legs.div_ceil(MAX_PER_MESSAGE);
    let detail = format!(
        "{} legs across {} of {} chains; {total} instruments in {messages} messages",
        report.legs, report.priced, report.chains
    );
    engine.stage_done(Stage::AtmBand, detail.clone());
    engine.set_option_universe(legs, total, messages);
    println!("ATM +-5 band selected: {detail}");
    engine.note(EventKind::Catalog, detail);
    notify(
        Severity::Info,
        format!(
            "the trading universe is built: {} of {} spots priced in one REST poll, {} option \
             legs across {} of {} chains, {total} instruments batched into {messages} subscribe \
             messages",
            prices.units.len(),
            prices.requested,
            report.legs,
            report.priced,
            report.chains
        ),
    );

    if !report.unpriced.is_empty() {
        engine.note(
            EventKind::Problem,
            format!(
                "{} chain(s) had no spot price and contributed no legs",
                report.unpriced.len()
            ),
        );
    }
    if report.unroutable > 0 || report.duplicate_routes > 0 {
        engine.note(
            EventKind::Problem,
            format!(
                "{} instrument(s) carry an unusable security id and {} share a route, so their \
                 packets can never be delivered",
                report.unroutable, report.duplicate_routes
            ),
        );
    }

    if total > MAX_PER_CONNECTION {
        let over = total - MAX_PER_CONNECTION;
        let detail = format!(
            "{total} instruments is {over} over the {MAX_PER_CONNECTION} a single connection \
             holds, and a second socket is not built; reduce the strikes per side or drop \
             underlyings"
        );
        engine.stage_blocked(Stage::OptionSubscribe, detail.clone());
        engine.note(EventKind::Problem, detail.clone());
        eprintln!("Subscription universe over capacity: {detail}");
        notify(Severity::Problem, detail);
        return None;
    }

    Some(market)
}

pub(crate) async fn load_universe(
    engine: &EngineState,
    as_of: &str,
    pacer: &Pacer,
) -> Result<Catalog> {
    engine.stage_begin(Stage::InstrumentDownload);
    engine.record_rest_call();
    notify(
        Severity::Info,
        format!("fetching the Dhan instrument master for trading day {as_of}"),
    );
    let instrument_master = match download_instrument_master(as_of, pacer).await {
        Ok(downloaded) => downloaded,
        Err(error) => {
            let detail = format!("{error:#}");
            engine.stage_failed(Stage::InstrumentDownload, detail.clone());
            notify(
                Severity::Problem,
                format!(
                    "the instrument master for {as_of} could not be fetched, so no universe can \
                     be built today: {detail}"
                ),
            );
            return Err(error);
        }
    };
    notify(
        Severity::Info,
        format!(
            "the instrument master for {as_of} is {} ({} bytes)",
            if instrument_master.reused {
                "already on disk and was reused"
            } else {
                "downloaded"
            },
            instrument_master.bytes
        ),
    );
    engine.stage_done(
        Stage::InstrumentDownload,
        format!("{}", instrument_master.path.display()),
    );

    engine.stage_begin(Stage::InstrumentParse);
    let parse_path = instrument_master.path.clone();
    let parsed = tokio::task::spawn_blocking(move || load_instrument_master(&parse_path)).await;
    let master = match parsed {
        Ok(Ok(master)) => master,
        Ok(Err(error)) => {
            engine.stage_failed(Stage::InstrumentParse, format!("{error:#}"));
            return Err(error);
        }
        Err(error) => {
            let detail = format!("the instrument parse task failed: {error}");
            engine.stage_failed(Stage::InstrumentParse, detail.clone());
            return Err(anyhow::anyhow!(detail));
        }
    };
    println!(
        "Instrument master: {} option contracts, {} spot rows from {} CSV rows",
        master.report.option_rows, master.report.spot_rows, master.report.total_rows
    );
    engine.stage_done(
        Stage::InstrumentParse,
        format!(
            "{} option contracts, {} spot rows from {} CSV rows",
            master.report.option_rows, master.report.spot_rows, master.report.total_rows
        ),
    );

    engine.stage_begin(Stage::SpotMasterList);
    match build_catalog(&master, as_of) {
        Ok(catalog) => {
            engine.stage_done(
                Stage::SpotMasterList,
                format!(
                    "{} spot, {} ladders, {} planned legs",
                    catalog.spot.len(),
                    catalog.report.band_chains,
                    catalog.report.band_legs
                ),
            );
            Ok(catalog)
        }
        Err(error) => {
            engine.stage_failed(Stage::SpotMasterList, format!("{error:#}"));
            Err(error)
        }
    }
}
