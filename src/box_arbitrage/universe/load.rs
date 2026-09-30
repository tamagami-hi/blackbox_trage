use std::collections::BTreeMap;

use anyhow::Result;

use super::{Catalog, build_catalog};
use crate::box_arbitrage::universe::band;
use crate::control::profiles::DECIDED_MIN_DAYS_TO_EXPIRY;
use crate::dhan::dhan_oauth::DhanCredentials;
use crate::dhan::dhan_rest_polls;
use crate::dhan::instrument_dl::download_instrument_master;
use crate::dhan::instruments::load_instrument_master;
use crate::dhan::instruments::subscription::{MAX_PER_CONNECTION, MAX_PER_MESSAGE, Subscription};
use crate::dhan::pacing::Pacer;
use crate::market_data::MarketState;
use crate::pipeline::Stage;
use crate::server::state::{EngineState, EventKind, now_millis};
use crate::telegram::{Notice, Topic};

pub(crate) async fn build_option_universe(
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
            Notice::problem(
                Topic::Universe,
                "the spot price poll failed, so no option universe was built",
            )
            .fact("spots asked for", catalog.spot.instruments.len())
            .error(detail)
            .next("the engine retries the whole cycle with backoff; no chain is subscribed until a poll prices the spots")
            .send();
            return None;
        }
    };
    let desk = engine.spot_desk();
    desk.carry(catalog.spot.instruments.clone());
    desk.absorb(&prices.units, tokio::time::Instant::now(), now_millis());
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
        &catalog.held,
    );
    let legs = market.contracts();
    if legs == 0 {
        let detail = "no option legs came out of the band".to_owned();
        engine.stage_failed(Stage::AtmBand, detail.clone());
        engine.stage_blocked(
            Stage::OptionSubscribe,
            "the band produced no legs, so there is nothing to subscribe",
        );
        Notice::problem(Topic::Universe, detail)
            .fact("chains", report.chains)
            .fact("chains priced", report.priced)
            .next("nothing is subscribed; check the spot prices and the ATM band on the console")
            .send();
        return None;
    }

    let total = legs;
    let messages = legs.div_ceil(MAX_PER_MESSAGE);
    let detail = format!(
        "{} legs across {} of {} chains, {} retained for boxes still held; {total} instruments \
         in {messages} messages, with no spot, since spots come by REST (FEED-16)",
        report.legs, report.priced, report.chains, report.retained
    );
    engine.stage_done(Stage::AtmBand, detail.clone());
    engine.set_option_universe(legs, total, messages);
    println!("ATM +-5 band selected: {detail}");
    engine.note(EventKind::Catalog, detail);
    Notice::info(Topic::Universe, "the trading universe is built")
        .fact(
            "spots priced",
            format!("{} of {}", prices.units.len(), prices.requested),
        )
        .fact("option legs", report.legs)
        .fact("chains", format!("{} of {}", report.priced, report.chains))
        .fact(
            "subscription",
            format!("{total} instruments in {messages} messages"),
        )
        .send();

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
        Notice::problem(
            Topic::Universe,
            "the universe is too large for one feed connection, so nothing is subscribed",
        )
        .fact("instruments", total)
        .fact("per connection", MAX_PER_CONNECTION)
        .error(detail)
        .next("reduce the strikes per side or drop underlyings, then restart the cycle")
        .send();
        return None;
    }

    Some(market)
}

fn settled_by_the_broker(engine: &EngineState, expired: &[i32]) {
    let detail = format!(
        "{} leg(s) of boxes still on the book expired before today; Dhan squares off expiring \
         positions itself, so they are closed at the broker while the book still holds them: \
         {expired:?}",
        expired.len()
    );
    println!("{detail}");
    engine.note(EventKind::Catalog, detail.clone());
    Notice::info(Topic::Universe, "a box on the book outlived its expiry")
        .error(detail)
        .next("reconcile those boxes against the Dhan positions and contract note; the engine does not mark them flat by itself")
        .send();
}

fn unpriceable(engine: &EngineState, missing: &[i32]) {
    let detail = format!(
        "{} contract(s) of boxes still held are not in today's instrument master, so the feed \
         cannot price them and no exit or unwind can be sent for them: {missing:?}",
        missing.len()
    );
    eprintln!("{detail}");
    engine.note(EventKind::Problem, detail.clone());
    Notice::problem(
        Topic::Universe,
        "a held box has contracts today's universe cannot subscribe",
    )
    .error(detail)
    .next("close or reconcile those legs by hand in the Dhan terminal; the engine cannot see them")
    .send();
}

fn unparsed(as_of: &str, detail: String) {
    Notice::problem(
        Topic::Universe,
        "the instrument master could not be parsed, so no universe can be built",
    )
    .fact("trading day", as_of)
    .error(detail)
    .next("the engine retries the cycle with backoff; a master Dhan changed the shape of needs a code change")
    .send();
}

pub(crate) async fn load_universe(
    engine: &EngineState,
    as_of: &str,
    pacer: &Pacer,
    held: &BTreeMap<i32, String>,
) -> Result<Catalog> {
    engine.stage_begin(Stage::InstrumentDownload);
    engine.record_rest_call();
    let instrument_master = match download_instrument_master(as_of, pacer).await {
        Ok(downloaded) => downloaded,
        Err(error) => {
            let detail = format!("{error:#}");
            engine.stage_failed(Stage::InstrumentDownload, detail.clone());
            Notice::problem(
                Topic::Universe,
                "the instrument master could not be fetched, so no universe can be built",
            )
            .fact("trading day", as_of)
            .error(detail)
            .next("the engine retries the cycle with backoff; nothing trades until it loads")
            .send();
            return Err(error);
        }
    };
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
            let detail = format!("{error:#}");
            engine.stage_failed(Stage::InstrumentParse, detail.clone());
            unparsed(as_of, detail);
            return Err(error);
        }
        Err(error) => {
            let detail = format!("the instrument parse task failed: {error}");
            engine.stage_failed(Stage::InstrumentParse, detail.clone());
            unparsed(as_of, detail.clone());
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
    let trading_days = engine
        .active_profile()
        .await
        .map_or(DECIDED_MIN_DAYS_TO_EXPIRY, |profile| {
            profile.selector.min_days_to_expiry
        });
    match build_catalog(&master, as_of, trading_days, engine.holidays())
        .map(|catalog| catalog.retaining(&master, held))
    {
        Ok(catalog) => {
            if !catalog.report.held_expired.is_empty() {
                settled_by_the_broker(engine, &catalog.report.held_expired);
            }
            if !catalog.report.held_missing.is_empty() {
                unpriceable(engine, &catalog.report.held_missing);
            }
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
