use std::time::Duration;

use anyhow::Result;

use super::ExecutionChannels;
use super::maintenance::prune_daily_data;
use super::universe::{build_option_universe, load_universe};
use crate::dhan_api::dhan_oauth;
use crate::dhan_api::dhan_ws::ws_dhan_connection;
use crate::dhan_api::instruments::Catalog;
use crate::dhan_api::pacing::Pacer;
use crate::dhan_api::static_ip;
use crate::market::clock;
use crate::market::session;
use crate::market_data::MarketState;
use crate::pipeline::Stage;
use crate::server::report::report_catalog;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::telegram::{Severity, notify};

pub(super) async fn cycle(
    engine: &EngineState,
    loaded_for: &mut Option<String>,
    market: &mut Option<MarketState>,
    catalog: &mut Option<Catalog>,
    channels: ExecutionChannels,
    pacer: &Pacer,
) -> Result<()> {
    engine.set_phase(Phase::Authenticating, "");

    let forced = engine.take_login_request();
    let credentials = match dhan_oauth::get_credentials(engine, forced, pacer).await {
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

    assert_static_ip(engine, &credentials, pacer).await;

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
        match load_universe(engine, &as_of, pacer).await {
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

                *market = build_option_universe(engine, &credentials, &built, pacer).await;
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
        channels,
        pacer.clone(),
    )
    .await
}

async fn assert_static_ip(
    engine: &EngineState,
    credentials: &dhan_oauth::DhanCredentials,
    pacer: &Pacer,
) {
    engine.stage_begin(Stage::StaticIp);
    let assertion =
        static_ip::assert_live(&credentials.client_id, &credentials.access_token, pacer).await;
    let detail = assertion.describe();
    println!("Static IP: {detail}");
    engine.static_ip_asserted(&assertion);

    if assertion.permits_placement() {
        engine.stage_done(Stage::StaticIp, detail);
        return;
    }
    engine.stage_blocked(Stage::StaticIp, detail.clone());
    engine.note(EventKind::Problem, detail.clone());
    notify(Severity::Problem, format!("static IP: {detail}"));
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
