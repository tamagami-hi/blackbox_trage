use super::recovery::{Cycled, Ended};
use super::session::Session;
use super::universe::DayUniverse;
use super::{Attached, ExecutionChannels};
use crate::box_arbitrage::universe::band::STRIKES_PER_SIDE;
use crate::box_arbitrage::universe::load::load_universe;
use crate::box_arbitrage::universe::{Catalog, write_master_list};
use crate::dhan::dhan_rest_polls::{self, Prices};
use crate::dhan::dhan_ws::{Connection, ws_dhan_connection};
use crate::dhan::pacing::Pacer;
use crate::dhan::sockets::Socket;
use crate::dhan::token;
use crate::market::calendar::{self, Holidays};
use crate::market::clock;
use crate::market::session as trading_session;
use crate::pipeline::Stage;
use crate::server::report::report_catalog;
use crate::server::state::{EngineState, EventKind, Phase};
use crate::telegram::{Notice, Topic};

pub(super) async fn cycle(
    engine: &EngineState,
    universe: &mut DayUniverse,
    channels: ExecutionChannels,
    parts: &mut Attached<'_>,
) -> Cycled {
    engine.set_phase(Phase::Authenticating, "");

    let forced = engine.take_token_request();
    let credentials = match token::get_credentials(engine, forced).await {
        Ok(credentials) => credentials,
        Err(error) => {
            let detail = format!("{error:#}");
            let before = engine.snapshot();
            if before.phase != Phase::AuthFailed || before.detail != detail {
                Notice::problem(
                    Topic::Token,
                    "no Dhan token from the broker login service, so the engine has no session",
                )
                .error(detail.clone())
                .next(
                    "the engine asks again with a growing backoff; nothing is evaluated or \
                         traded until a token arrives. Fetch the token from the console to ask now",
                )
                .send();
            }
            engine.set_phase(Phase::AuthFailed, detail.clone());
            return Cycled::TokenFailed(detail);
        }
    };

    let now = clock::now_seconds();
    if !trading_session::feed_window_open(now) {
        let seconds = trading_session::seconds_until_next_token_fetch(now).max(0);
        park(
            engine,
            parked_detail(now, &calendar::current(), seconds),
            seconds,
        )
        .await;
        return Cycled::Parked;
    }
    if !engine.any_algorithm_on() {
        park_unused(engine).await;
        return Cycled::Parked;
    }
    publish_session(engine, &credentials, &channels).await;

    let as_of = match crate::market::ist_today() {
        Ok(as_of) => as_of,
        Err(error) => return Cycled::UniverseFailed(format!("{error:#}")),
    };
    if !universe.loaded_for(&as_of) {
        hold_until(
            engine,
            trading_session::seconds_until_universe_phase(clock::now_seconds()),
            Stage::InstrumentDownload,
            trading_session::UNIVERSE_LABEL,
            "the instrument download",
        )
        .await;

        engine.set_phase(Phase::LoadingInstruments, format!("trading day {as_of}"));
        let held = channels.exposure.borrow().held_legs.clone();
        match load_universe(engine, &as_of, parts.pacer, &held).await {
            Ok(built) => {
                report_catalog(&built);
                write_list(&built, &as_of, STRIKES_PER_SIDE).await;
                engine.set_catalog(&as_of, &built);

                let overrun = trading_session::universe_overrun_seconds(clock::now_seconds());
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
                universe.load(&as_of, built);
            }
            Err(error) => {
                let detail = format!("{error:#}");
                engine.set_phase(Phase::InstrumentsFailed, detail.clone());
                return Cycled::UniverseFailed(detail);
            }
        }
    }

    if let Some(catalog) = universe.awaiting_band() {
        hold_until(
            engine,
            trading_session::seconds_until_feed_phase(clock::now_seconds()),
            Stage::SpotPrices,
            trading_session::FEED_LABEL,
            "the spot price poll",
        )
        .await;
        let polled = poll_spots(engine, &credentials, catalog, parts.pacer).await;
        if let Err(detail) = universe.settle(engine, polled) {
            return Cycled::UniverseFailed(detail);
        }
        if let Some((catalog, per_side)) = universe.narrowed() {
            write_list(catalog, &as_of, per_side).await;
        }
    }
    if let Some(refused) = universe.refused() {
        return Cycled::UniverseFailed(refused.to_owned());
    }
    let Some(market) = universe.market_mut() else {
        return Cycled::UniverseFailed(format!("no subscribable universe was built for {as_of}"));
    };

    engine.set_phase(Phase::Ready, "");
    let ended = ws_dhan_connection(
        Connection {
            client_id: &credentials.client_id,
            access_token: &credentials.access_token,
            state: engine,
            channels,
            pacer: parts.pacer.clone(),
            background: parts.background,
        },
        market,
    )
    .await;
    match &ended {
        Ended::WindowClosed | Ended::Closed { .. } => {
            engine.socket_closed_cleanly(Socket::MainFeed);
        }
        Ended::Disconnected { .. } | Ended::NeverOpened(_) => {}
        Ended::Lost { detail, .. } => engine.socket_held(Socket::MainFeed, detail),
    }
    Cycled::Feed(ended)
}

async fn publish_session(
    engine: &EngineState,
    credentials: &token::DhanCredentials,
    channels: &ExecutionChannels,
) {
    engine.refresh_order_stream_tail().await;
    engine.publish_session(Some(Session::dhan(
        &credentials.client_id,
        &credentials.access_token,
        channels.exposure.clone(),
    )));
}

async fn poll_spots(
    engine: &EngineState,
    credentials: &token::DhanCredentials,
    catalog: &Catalog,
    pacer: &Pacer,
) -> anyhow::Result<Prices> {
    engine.stage_begin(Stage::SpotPrices);
    dhan_rest_polls::last_prices_with_retry(
        &credentials.client_id,
        &credentials.access_token,
        &catalog.spot.instruments,
        pacer,
    )
    .await
}

async fn write_list(catalog: &Catalog, as_of: &str, per_side: usize) {
    match write_master_list(catalog, as_of, per_side).await {
        Ok(path) => println!(
            "Subscription master list at ATM +-{per_side} written to {}",
            path.display()
        ),
        Err(error) => eprintln!("Warning: could not write the master list: {error:#}"),
    }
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

fn parked_detail(now: i64, holidays: &Holidays, seconds: i64) -> String {
    if calendar::is_trading_day(clock::ist_day_number(now), holidays) {
        return format!(
            "the feed window closed at {}; nothing reconnects today, so the engine waits {} for \
             the {} token fetch",
            trading_session::FEED_CLOSE_LABEL,
            clock::describe(seconds),
            trading_session::TOKEN_FETCH_LABEL
        );
    }
    format!(
        "today is not a trading day ({}), so nothing runs but the token fetch: no instrument \
         download, no feed, no subscription. The engine waits {} for the {} token fetch; the next \
         session is {}",
        trading_session::state_at(now, holidays).label(),
        clock::describe(seconds),
        trading_session::TOKEN_FETCH_LABEL,
        trading_session::next_trading_day_iso(now, holidays)
    )
}

async fn park(engine: &EngineState, detail: String, seconds: i64) {
    let changed = engine.wait_for_calendar_change();
    println!("{detail}");
    engine.set_phase(Phase::FeedDisconnected, detail.clone());
    engine.stage_hold(Stage::OptionSubscribe, detail.clone());
    engine.note(EventKind::Feed, detail);
    tokio::select! {
        () = tokio::time::sleep(crate::market::clock::wait_of(seconds)) => {}
        () = changed => {}
    }
}

pub(super) const UNUSED_DETAIL: &str = "no algorithm is on, so nothing runs but the token fetch: no \
     instrument download, no feed, no subscription. Switch one on from the Algorithms panel \
     outside 08:45 to 15:45 IST on a trading day";

async fn park_unused(engine: &EngineState) {
    let mut authority = engine.authority();
    authority.mark_unchanged();
    println!("{UNUSED_DETAIL}");
    engine.set_phase(Phase::FeedDisconnected, UNUSED_DETAIL);
    engine.stage_hold(Stage::OptionSubscribe, UNUSED_DETAIL.to_owned());
    engine.note(EventKind::Feed, UNUSED_DETAIL);
    while !engine.any_algorithm_on() {
        if authority.changed().await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/cycle.rs"]
mod tests;
