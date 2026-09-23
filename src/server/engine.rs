use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::watch;

use crate::control::Switch;
use crate::dhan_api::dhan_oauth;
use crate::dhan_api::dhan_oauth::DhanCredentials;
use crate::dhan_api::dhan_rest_polls;
use crate::dhan_api::dhan_ws::ws_dhan_connection;
use crate::dhan_api::instrument_dl::download_instrument_master;
use crate::dhan_api::instruments::band;
use crate::dhan_api::instruments::subscription::{
    MAX_PER_CONNECTION, MAX_PER_MESSAGE, Subscription,
};
use crate::dhan_api::instruments::{Catalog, build_catalog, load_instrument_master};
use crate::execution::holdings::Holdings;
use crate::execution::journal::journal_path;
use crate::margin::admission::Reservations;
use crate::market::clock;
use crate::market::session;
use crate::market_data::MarketState;
use crate::pipeline::Stage;
use crate::server::report::report_catalog;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::storage::db::Health;
use crate::storage::retention;
use crate::telegram::{Severity, notify};

const RETRY_MIN: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(300);
const DISCONNECTS_BEFORE_ALERT: u64 = 5;

pub(crate) async fn run(engine: EngineState) -> Result<()> {
    let mut backoff = RETRY_MIN;
    let mut loaded_for: Option<String> = None;
    let mut market: Option<MarketState> = None;
    let mut catalog: Option<Catalog> = None;
    let mut reset_day: Option<i64> = None;
    let mut holdings: Option<(String, Holdings)> = None;

    loop {
        if engine.switch_value(Switch::Kill) {
            engine.halted("the kill switch is engaged; the engine will not cycle");
            loaded_for = None;
            market = None;
            catalog = None;
            tokio::select! {
                () = engine.wait_for_control_change() => continue,
                day = wait_for_reset(reset_day) => {
                    reset_day = Some(day);
                    continue;
                }
            }
        }

        ensure_schema(&engine).await;

        let committed = match ensure_holdings(&engine, &mut holdings).await {
            Some(committed) => committed,
            None => {
                tokio::select! {
                    () = tokio::time::sleep(backoff) => {
                        backoff = (backoff * 2).min(RETRY_MAX);
                    }
                    day = wait_for_reset(reset_day) => reset_day = Some(day),
                }
                continue;
            }
        };

        let wake = tokio::select! {
            result = cycle(&engine, &mut loaded_for, &mut market, &mut catalog, committed) => Wake::Cycle(result),
            day = wait_for_reset(reset_day) => Wake::Reset(day),
            () = engine.wait_for_control_change() => Wake::Control,
            () = engine.wait_for_login_request() => Wake::Login,
        };
        let outcome = match wake {
            Wake::Control => continue,
            Wake::Login => {
                println!("A login was requested; releasing the feed and starting it now.");
                engine.feed_disconnected("a login was requested from the console");
                loaded_for = None;
                market = None;
                catalog = None;
                backoff = RETRY_MIN;
                continue;
            }
            Wake::Reset(day) => {
                reset_day = Some(day);
                let label = crate::market::clock::iso_date(day);
                println!("End-of-day reset for {label}; releasing the feed and the universe.");
                drain_day(&engine, &label).await;
                holdings = None;
                engine.session_reset(&label);
                engine.journal_sweep();
                loaded_for = None;
                market = None;
                catalog = None;
                backoff = RETRY_MIN;
                continue;
            }
            Wake::Cycle(outcome) => outcome,
        };

        match outcome {
            Ok(()) => {
                if engine.snapshot().feed.connected {
                    engine.feed_disconnected("the feed closed cleanly");
                }
                backoff = RETRY_MIN;
            }
            Err(error) => {
                let detail = format!("{error:#}");
                eprintln!("engine cycle failed: {detail}");
                if engine.snapshot().phase != Phase::AuthFailed {
                    engine.feed_disconnected(detail);
                }
            }
        }

        let snapshot = engine.snapshot();
        if snapshot.feed.disconnects == DISCONNECTS_BEFORE_ALERT
            && engine.market_state().is_tradeable()
        {
            notify(
                Severity::Problem,
                format!(
                    "the market feed has disconnected {} times; last reason: {}",
                    snapshot.feed.disconnects, snapshot.detail
                ),
            );
        }

        let now = clock::now_seconds();
        let parked = session::feed_window_open(now) && session::market_closed(now);
        let wait = if parked {
            let remaining = session::seconds_until_feed_close(now).max(0);
            let detail = format!(
                "the market closed at {}, so the feed carries nothing worth reconnecting for; \
                 waiting {} for the {} close rather than retrying into a silent socket",
                session::MARKET_CLOSE_LABEL,
                clock::describe(remaining),
                session::FEED_CLOSE_LABEL
            );
            println!("{detail}");
            engine.note(EventKind::Feed, detail);
            Duration::from_secs(remaining as u64)
        } else {
            println!("retrying in {}s", backoff.as_secs());
            backoff
        };

        tokio::select! {
            () = tokio::time::sleep(wait) => {
                if !parked {
                    backoff = (backoff * 2).min(RETRY_MAX);
                }
            }
            () = engine.wait_for_login_request() => {
                println!("a login was requested; retrying now");
                backoff = RETRY_MIN;
            }
        }
    }
}

async fn ensure_schema(engine: &EngineState) {
    let database = engine.database();
    if !database.configured() || database.health() == Health::Ready {
        return;
    }
    match database.ensure_schema().await {
        Ok(0) => {}
        Ok(applied) => {
            println!("Postgres reached; schema updated, {applied} migration(s) applied.");
            engine.note(
                EventKind::Phase,
                format!("Postgres reached and migrated, {applied} migration(s) applied"),
            );
        }
        Err(error) => eprintln!("Postgres still unreachable, staying file-only: {error:#}"),
    }
}

async fn drain_day(engine: &EngineState, trading_day: &str) {
    let snapshot = engine.snapshot();
    let Some(metrics) = snapshot.metrics.as_ref() else {
        return;
    };
    if let Err(error) = engine.database().ensure_schema().await {
        eprintln!(
            "Cannot drain {trading_day}: the schema is not in place; \
             the files remain on disk: {error:#}"
        );
        return;
    }
    match crate::storage::drain::drain(
        engine.database(),
        trading_day,
        &snapshot.pipeline,
        &metrics.limits,
    )
    .await
    {
        Ok(drained) => println!(
            "Drained {} to Postgres: {} stage row(s), {} limit row(s).",
            trading_day, drained.stages, drained.limits
        ),
        Err(error) => eprintln!(
            "Could not drain {trading_day} to Postgres; the files remain on disk: {error:#}"
        ),
    }
}

enum Wake {
    Cycle(Result<()>),
    Reset(i64),
    Control,
    Login,
}

async fn wait_for_reset(already_reset: Option<i64>) -> i64 {
    use crate::market::{clock, session};

    loop {
        let now = clock::now_seconds();
        let day = clock::ist_day_number(now);
        if session::reset_due(now) && already_reset != Some(day) {
            return day;
        }
        let wait = session::seconds_until_reset(now).max(1) as u64;
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

async fn ensure_holdings(
    engine: &EngineState,
    holdings: &mut Option<(String, Holdings)>,
) -> Option<watch::Receiver<Arc<Reservations>>> {
    let day = match crate::market::ist_today() {
        Ok(day) => day,
        Err(error) => {
            eprintln!("the trading day is unreadable, so execution cannot recover: {error:#}");
            return None;
        }
    };
    if let Some((recovered_for, held)) = holdings.as_ref()
        && recovered_for == &day
    {
        return Some(held.subscribe());
    }

    match Holdings::recover(&day, &journal_path(&day)).await {
        Ok((held, recovery)) => {
            let committed = held.subscribe();
            println!("{}", recovery.describe());
            engine.execution_recovered(&recovery);
            *holdings = Some((day, held));
            Some(committed)
        }
        Err(error) => {
            let detail = format!("{error:#}");
            eprintln!("the execution journal for {day} could not be recovered: {detail}");
            engine.execution_unrecoverable(&day, detail);
            None
        }
    }
}

async fn cycle(
    engine: &EngineState,
    loaded_for: &mut Option<String>,
    market: &mut Option<MarketState>,
    catalog: &mut Option<Catalog>,
    committed: watch::Receiver<Arc<Reservations>>,
) -> Result<()> {
    engine.set_phase(Phase::Authenticating, "");

    let forced = engine.take_login_request();
    let credentials = match dhan_oauth::get_credentials(engine, forced).await {
        Ok(credentials) => credentials,
        Err(error) => {
            let detail = format!("{error:#}");
            engine.set_phase(Phase::AuthFailed, detail.clone());
            notify(Severity::Problem, format!("Dhan login failed: {detail}"));
            anyhow::bail!(detail);
        }
    };

    if !session::feed_window_open(clock::now_seconds()) {
        park_until_tomorrow(engine).await;
        return Ok(());
    }

    let as_of = crate::market::ist_today()?;
    if loaded_for.as_deref() != Some(as_of.as_str()) {
        hold_until(
            engine,
            session::seconds_until_universe_phase(clock::now_seconds()),
            Stage::InstrumentDownload,
            session::UNIVERSE_LABEL,
            "the instrument download",
        )
        .await;

        engine.set_phase(Phase::LoadingInstruments, format!("trading day {as_of}"));
        match load_universe(engine, &as_of).await {
            Ok(built) => {
                report_catalog(&built);
                match crate::dhan_api::instruments::write_master_list(&built, &as_of).await {
                    Ok(path) => println!("Subscription master list written to {}", path.display()),
                    Err(error) => eprintln!("Warning: could not write the master list: {error:#}"),
                }
                prune_daily_data(engine).await;
                engine.set_catalog(&as_of, &built);

                let overrun = session::universe_overrun_seconds(clock::now_seconds());
                if overrun > 0 {
                    engine.note(
                        EventKind::Problem,
                        format!(
                            "the instrument universe finished {} past its 08:50 budget, so the \
                             feed phase has less room than intended",
                            clock::describe(overrun)
                        ),
                    );
                }

                hold_until(
                    engine,
                    session::seconds_until_feed_phase(clock::now_seconds()),
                    Stage::SpotPrices,
                    session::FEED_LABEL,
                    "the spot price poll",
                )
                .await;

                *market = build_option_universe(engine, &credentials, &built).await;
                *catalog = Some(built);
                *loaded_for = Some(as_of.clone());
            }
            Err(error) => {
                let detail = format!("{error:#}");
                engine.set_phase(Phase::InstrumentsFailed, detail.clone());
                anyhow::bail!(detail);
            }
        }
    }

    let Some(market) = market.as_mut() else {
        anyhow::bail!("no subscribable universe was built for {as_of}");
    };

    engine.set_phase(Phase::Ready, "");
    ws_dhan_connection(
        &credentials.client_id,
        &credentials.access_token,
        engine,
        market,
        committed,
    )
    .await
}

const DAILY_DATA: [(&str, &str, &str, i64); 2] = [
    ("data/instruments", "", ".csv", 7),
    ("data/subscriptions", "", ".json", 14),
];

async fn prune_daily_data(engine: &EngineState) {
    let now = clock::now_seconds();
    let outcome = tokio::task::spawn_blocking(move || {
        let mut swept = Vec::new();
        for (directory, prefix, suffix, keep_days) in DAILY_DATA {
            let root = crate::config::data_path(directory);
            match retention::sweep(&root, prefix, suffix, keep_days, now) {
                Ok(days) if days.is_empty() => {}
                Ok(days) => swept.push((directory, keep_days, days)),
                Err(error) => eprintln!("retention sweep of {directory} failed: {error:#}"),
            }
        }
        swept
    })
    .await;

    let swept = match outcome {
        Ok(swept) => swept,
        Err(error) => {
            eprintln!("the retention sweep task failed: {error}");
            return;
        }
    };

    for (directory, keep_days, days) in swept {
        let detail = format!(
            "pruned {} day(s) from {directory} beyond the {keep_days}-day window: {}",
            days.len(),
            days.join(", ")
        );
        println!("{detail}");
        engine.note(EventKind::Catalog, detail);
    }
}

async fn build_option_universe(
    engine: &EngineState,
    credentials: &DhanCredentials,
    catalog: &Catalog,
) -> Option<MarketState> {
    engine.stage_begin(Stage::SpotPrices);
    engine.record_rest_call();
    engine.record_quote_call();
    let prices = match dhan_rest_polls::last_prices_with_retry(
        &credentials.client_id,
        &credentials.access_token,
        &catalog.spot.instruments,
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

async fn hold_until(engine: &EngineState, seconds: i64, stage: Stage, label: &str, what: &str) {
    if seconds <= 0 {
        return;
    }
    let detail = format!(
        "holding until {label} before {what}; {} away, so the band is centred on the freshest \
         price the market offers",
        clock::describe(seconds)
    );
    println!("{detail}");
    engine.set_phase(Phase::LoadingInstruments, detail.clone());
    engine.stage_hold(stage, detail.clone());
    engine.note(EventKind::Phase, detail);
    tokio::time::sleep(Duration::from_secs(seconds as u64)).await;
}

async fn park_until_tomorrow(engine: &EngineState) {
    let seconds = session::seconds_until_login_open(clock::now_seconds()).max(0);
    let detail = format!(
        "the feed window closed at {}; nothing reconnects today, so the engine waits {} for the \
         {} login window",
        session::FEED_CLOSE_LABEL,
        clock::describe(seconds),
        session::LOGIN_LABEL
    );
    println!("{detail}");
    engine.set_phase(Phase::FeedDisconnected, detail.clone());
    engine.stage_hold(Stage::OptionSubscribe, detail.clone());
    engine.note(EventKind::Feed, detail);
    tokio::time::sleep(Duration::from_secs(seconds as u64)).await;
}

pub(crate) async fn load_universe(engine: &EngineState, as_of: &str) -> Result<Catalog> {
    engine.stage_begin(Stage::InstrumentDownload);
    engine.record_rest_call();
    notify(
        Severity::Info,
        format!("fetching the Dhan instrument master for trading day {as_of}"),
    );
    let instrument_master = match download_instrument_master(as_of).await {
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
