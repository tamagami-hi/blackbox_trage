use tokio::runtime::Handle;

use anyhow::Result;

use super::ExecutionChannels;
use super::maintenance::prune_daily_data;
use super::order_updates;
use crate::box_arbitrage::universe::Catalog;
use crate::box_arbitrage::universe::load::{build_option_universe, load_universe};
use crate::dhan::dhan_oauth;
use crate::dhan::dhan_ws::ws_dhan_connection;
use crate::dhan::order_stream::Endpoint;
use crate::dhan::pacing::Pacer;
use crate::dhan::sockets::Socket;
use crate::market::clock;
use crate::market::session;
use crate::market_data::MarketState;
use crate::pipeline::Stage;
use crate::server::report::report_catalog;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::telegram::{Notice, Topic};

pub(super) async fn cycle(
    engine: &EngineState,
    loaded_for: &mut Option<String>,
    market: &mut Option<MarketState>,
    catalog: &mut Option<Catalog>,
    channels: ExecutionChannels,
    pacer: &Pacer,
    background: &Handle,
) -> Result<()> {
    engine.set_phase(Phase::Authenticating, "");

    let forced = engine.take_login_request();
    let credentials = match dhan_oauth::get_credentials(engine, forced, pacer).await {
        Ok(credentials) => credentials,
        Err(error) => {
            let detail = format!("{error:#}");
            let before = engine.snapshot();
            if before.phase != Phase::AuthFailed || before.detail != detail {
                Notice::problem(
                    Topic::Login,
                    "the Dhan login failed, so the engine has no session",
                )
                .error(detail.clone())
                .next(
                    "the engine retries with a growing backoff; nothing is evaluated or \
                         traded until a session exists. A login from the console retries now",
                )
                .send();
            }
            engine.set_phase(Phase::AuthFailed, detail.clone());
            anyhow::bail!(detail);
        }
    };

    if !session::feed_window_open(clock::now_seconds()) {
        park_until_tomorrow(engine).await;
        return Ok(());
    }
    publish_order_updates(engine, &credentials, &channels).await;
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
        let held = channels.exposure.borrow().held_legs.clone();
        match load_universe(engine, &as_of, pacer, &held).await {
            Ok(built) => {
                report_catalog(&built);
                match crate::box_arbitrage::universe::write_master_list(&built, &as_of).await {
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
    let served = ws_dhan_connection(
        &credentials.client_id,
        &credentials.access_token,
        engine,
        market,
        channels,
        pacer.clone(),
        background,
    )
    .await;
    match &served {
        Ok(()) => engine.socket_closed_cleanly(Socket::MainFeed),
        Err(error) => engine.socket_held(Socket::MainFeed, &format!("{error:#}")),
    }
    served
}

async fn publish_order_updates(
    engine: &EngineState,
    credentials: &dhan_oauth::DhanCredentials,
    channels: &ExecutionChannels,
) {
    let tail = engine
        .active_profile()
        .await
        .and_then(|profile| profile.execution.order_stream_tail_ms);
    let session = tail.map(|tail_ms| order_updates::Session {
        endpoint: Endpoint::dhan(&credentials.client_id, &credentials.access_token),
        tail: std::time::Duration::from_millis(tail_ms),
        exposure: channels.exposure.clone(),
    });
    if session.is_none() {
        engine.note(
            EventKind::Problem,
            "the active profile sets no order stream tail, so the order update socket stays \
             closed and nothing is evaluated either",
        );
    }
    engine.publish_order_update_session(session);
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
    tokio::time::sleep(crate::market::clock::wait_of(seconds)).await;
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
    tokio::time::sleep(crate::market::clock::wait_of(seconds)).await;
}
