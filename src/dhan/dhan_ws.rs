use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::depth_slots::Capacity;
use super::depth_waiting::Waiting;
use super::depth_ws::LiveSlots;
use super::feed_packets::decode_frame;
use super::instruments::segments::ExchangeSegment;
use super::instruments::subscription::{MAX_PER_MESSAGE, Subscription};
use super::pacing::Pacer;
use super::socket_admission::wait_for_a_slot;
use super::sockets::Socket;
use crate::box_arbitrage::watcher::launch::Launch;
use crate::box_arbitrage::watcher::watchlist::Watched;
use crate::market::clock::elapsed_us;
use crate::market::{clock, session};
use crate::market_data::MarketState;
use crate::market_data::snapshot::SnapshotPublisher;
use crate::pipeline::Stage;
use crate::server::engine::ExecutionChannels;
use crate::server::engine::recovery::{Ended, SETTLED_MILLIS};
use crate::server::state::{EngineState, EventKind, now_millis};
use crate::telegram::{Notice, Topic};

const DHAN_WEBSOCKET_URL: &str = "wss://api-feed.dhan.co/";

const REQUEST_TICKER: u16 = 15;
pub(crate) const REQUEST_FULL: u16 = 21;

const SUBSCRIBE_GAP: Duration = Duration::from_millis(50);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(15);
const CAPTURE_FLOOR_US: u64 = 2_000;

pub(crate) fn feed_url(client_id: &str, access_token: &str) -> String {
    format!("{DHAN_WEBSOCKET_URL}?version=2&token={access_token}&clientId={client_id}&authType=2")
}

struct Sent {
    messages: usize,
    instruments: usize,
    largest: usize,
}

pub(crate) struct Connection<'parts> {
    pub(crate) client_id: &'parts str,
    pub(crate) access_token: &'parts str,
    pub(crate) state: &'parts EngineState,
    pub(crate) channels: ExecutionChannels,
    pub(crate) pacer: Pacer,
    pub(crate) background: &'parts Handle,
    pub(crate) watchlist: &'parts watch::Sender<Arc<Watched>>,
    pub(crate) depth_sockets: &'parts watch::Receiver<Capacity>,
    pub(crate) deep_live: &'parts mut watch::Receiver<LiveSlots>,
    pub(crate) waiting: &'parts Arc<Waiting>,
}

pub(crate) async fn ws_dhan_connection(parts: Connection<'_>, market: &mut MarketState) -> Ended {
    let Connection {
        client_id,
        access_token,
        state,
        channels,
        pacer,
        background,
        watchlist,
        depth_sockets,
        deep_live,
        waiting,
    } = parts;
    let ws_url = feed_url(client_id, access_token);

    let admitted = wait_for_a_slot(state, Socket::MainFeed).await;
    let (mut ws_stream, response) = match connect_async(&ws_url).await {
        Ok(opened) => opened,
        Err(error) => {
            return Ended::NeverOpened(format!("the Dhan feed socket would not open: {error}"));
        }
    };
    drop(admitted);

    println!("Dhan feed connected: HTTP {}", response.status());
    state.feed_connected();
    state.socket_opened(Socket::MainFeed);

    let generation = market.begin_generation();
    let since = Instant::now();
    let origin_ms = now_millis();
    let closing = tokio::time::sleep(clock::wait_of(session::seconds_until_feed_close(
        clock::now_seconds(),
    )));
    tokio::pin!(closing);
    state.feed_generation(generation, market.coverage(), origin_ms);
    let spots = market.spot_subscriptions();
    let options = market.option_subscriptions();

    state.stage_begin(Stage::OptionSubscribe);
    let sent = match subscribe(&mut ws_stream, &spots, &options).await {
        Ok(sent) => sent,
        Err((error, sent)) => {
            let detail = format!(
                "sent {} of {} messages covering {} of {} instruments before failing: {error:#}",
                sent.messages,
                message_count(&spots) + message_count(&options),
                sent.instruments,
                spots.len() + options.len()
            );
            state.stage_failed(Stage::OptionSubscribe, detail.clone());
            state.feed_subscribed(sent.instruments, sent.messages, sent.largest);
            return Ended::lost(detail, settled(since, 0));
        }
    };

    let detail = format!(
        "{} spots in Ticker and {} legs in Full, {} instruments in {} messages, generation {generation}",
        spots.len(),
        options.len(),
        sent.instruments,
        sent.messages
    );
    state.stage_progress(
        Stage::OptionSubscribe,
        format!("{detail}; waiting for the first routed packet"),
    );
    state.feed_subscribed(sent.instruments, sent.messages, sent.largest);
    println!("Dhan feed subscribed: {detail}");
    state.note(EventKind::Feed, detail);

    let (mut publisher, snapshots) = SnapshotPublisher::new(CAPTURE_FLOOR_US);
    let launch = Launch {
        state,
        client_id,
        access_token,
        pacer: &pacer,
        channels: &channels,
        snapshots: &snapshots,
        watchlist,
        depth_sockets,
        background,
        since,
    };
    let mut evaluation = crate::box_arbitrage::watcher::launch::launch(&launch).await;
    market.watch_deep(&watched_ids(&deep_live.borrow_and_update()));
    let mut frames_seen = 0u64;
    let mut sweeps: Vec<u64> = Vec::with_capacity(8);
    let mut previous_frame_us: Option<u64> = None;
    let mut reported_spot = false;
    let mut reported_depth = false;
    let mut delivering = false;
    let mut keepalive = tokio::time::interval(KEEPALIVE_INTERVAL);
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    keepalive.tick().await;

    loop {
        let held_back = publisher.held_back_for(elapsed_us(since));
        let message = tokio::select! {
            biased;
            () = &mut closing => {
                let detail = format!(
                    "the trading day's feed window ended at {}, so the socket is being closed",
                    session::FEED_CLOSE_LABEL
                );
                println!("{detail}");
                state.note(EventKind::Feed, detail);
                if let Err(error) = ws_stream.close(None).await {
                    eprintln!("the Dhan socket would not close cleanly: {error}");
                }
                return Ended::WindowClosed;
            }
            () = state.wait_for_profile_applied() => {
                drop(evaluation.take());
                println!("A profile revision was applied; the Watcher restarts on it");
                evaluation = crate::box_arbitrage::watcher::launch::launch(&launch).await;
                continue;
            }
            () = tokio::time::sleep(held_back.unwrap_or_default()), if held_back.is_some() => {
                if publisher.capture(market, since) {
                    state.feed_snapshot(publisher.stats());
                }
                continue;
            }
            changed = deep_live.changed() => {
                if changed.is_ok() {
                    market.watch_deep(&watched_ids(&deep_live.borrow_and_update()));
                }
                continue;
            }
            () = waiting.ready() => {
                market.apply_deep(waiting.take());
                if publisher.capture(market, since) {
                    state.feed_snapshot(publisher.stats());
                }
                continue;
            }
            _ = keepalive.tick() => {
                if let Err(error) = ws_stream.send(Message::Ping(Vec::new().into())).await {
                    return Ended::lost(
                        format!("a keepalive ping could not be sent to Dhan: {error}"),
                        settled(since, frames_seen),
                    );
                }
                continue;
            }
            message = ws_stream.next() => match message {
                Some(message) => message,
                None => {
                    return Ended::lost(
                        "the Dhan feed socket ended",
                        settled(since, frames_seen),
                    );
                }
            },
        };

        let message = match message {
            Ok(message) => message,
            Err(error) => {
                return Ended::lost(
                    format!("the Dhan feed socket failed: {error}"),
                    settled(since, frames_seen),
                );
            }
        };
        match message {
            Message::Binary(data) => {
                frames_seen += 1;
                let now_us = elapsed_us(since);
                let gap = frame_gap(previous_frame_us, now_us);
                previous_frame_us = Some(now_us);
                let frame = decode_frame(&data);
                sweeps.clear();
                let disconnect = market.apply_frame(&frame, now_us, &mut sweeps);
                let coverage = market.coverage();
                state.feed_frame(data.len(), coverage, &sweeps, gap, origin_ms);

                if publisher.capture(market, since) {
                    state.feed_snapshot(publisher.stats());
                }

                if !delivering && coverage.updates_this_tick > 0 {
                    delivering = true;
                    let detail = format!(
                        "{} instruments subscribed over {} messages; first routed packet {}ms \
                         after the socket opened, generation {generation}",
                        sent.instruments,
                        sent.messages,
                        now_us / 1_000
                    );
                    state.stage_done(Stage::OptionSubscribe, detail.clone());
                    println!("Dhan feed delivering: {detail}");
                    Notice::info(Topic::Feed, "the Dhan market feed is live and delivering")
                        .fact(
                            "subscribed",
                            format!(
                                "{} instruments in {} messages",
                                sent.instruments, sent.messages
                            ),
                        )
                        .fact("first packet after", format!("{}ms", now_us / 1_000))
                        .fact("generation", generation)
                        .send();
                }

                if !reported_spot
                    && coverage.spots_live > 0
                    && let Some(text) = market.first_live_spot(now_us)
                {
                    println!("First spot tick decoded: {text}");
                    state.note(EventKind::Feed, format!("first spot tick: {text}"));
                    reported_spot = true;
                }
                if !reported_depth
                    && coverage.depth_live > 0
                    && let Some(text) = market.first_live_book(now_us)
                {
                    println!("First option book decoded: {text}");
                    state.note(EventKind::Feed, format!("first option book: {text}"));
                    reported_depth = true;
                }
                if let Some(code) = disconnect {
                    state.socket_disconnected_by_dhan(Socket::MainFeed, code);
                    return Ended::Disconnected {
                        code,
                        detail: "the main feed's own frame carried the code".to_owned(),
                    };
                }
            }
            Message::Text(text) => {
                frames_seen += 1;
                let now_us = elapsed_us(since);
                let gap = frame_gap(previous_frame_us, now_us);
                previous_frame_us = Some(now_us);
                state.feed_frame(text.len(), market.coverage(), &[], gap, origin_ms);
                println!("Dhan text message: {text}");
            }
            Message::Ping(data) => {
                if let Err(error) = ws_stream.send(Message::Pong(data)).await {
                    return Ended::lost(
                        format!("a pong could not be sent to Dhan: {error}"),
                        settled(since, frames_seen),
                    );
                }
            }
            Message::Close(frame) => {
                println!("Dhan feed closed: {frame:?}");
                return Ended::Closed {
                    detail: format!("Dhan closed the feed socket: {frame:?}"),
                    settled: settled(since, frames_seen),
                };
            }
            Message::Pong(_) | Message::Frame(_) => {}
        }
    }
}

fn watched_ids(
    live: &[std::collections::BTreeSet<Subscription>],
) -> std::collections::BTreeSet<(ExchangeSegment, i32)> {
    live.iter()
        .flatten()
        .filter_map(|instrument| {
            instrument
                .security_id
                .parse::<i32>()
                .ok()
                .map(|id| (instrument.segment, id))
        })
        .collect()
}

fn settled(since: Instant, frames_seen: u64) -> bool {
    frames_seen > 0 || since.elapsed().as_millis() as i64 >= SETTLED_MILLIS
}

fn frame_gap(previous_us: Option<u64>, now_us: u64) -> Option<u64> {
    previous_us.map(|previous| now_us.saturating_sub(previous))
}

fn message_count(instruments: &[Subscription]) -> usize {
    instruments.len().div_ceil(MAX_PER_MESSAGE)
}

async fn subscribe<Socket>(
    socket: &mut Socket,
    spots: &[Subscription],
    options: &[Subscription],
) -> std::result::Result<Sent, (anyhow::Error, Sent)>
where
    Socket: SinkExt<Message> + Unpin,
    <Socket as futures_util::Sink<Message>>::Error: std::error::Error + Send + Sync + 'static,
{
    let mut sent = Sent {
        messages: 0,
        instruments: 0,
        largest: 0,
    };

    for (code, instruments) in [(REQUEST_TICKER, spots), (REQUEST_FULL, options)] {
        for batch in instruments.chunks(MAX_PER_MESSAGE) {
            if sent.messages > 0 {
                tokio::time::sleep(SUBSCRIBE_GAP).await;
            }
            let message = Message::Text(subscribe_request(code, batch).into());
            if let Err(error) = socket.send(message).await {
                return Err((
                    anyhow::Error::new(error).context(format!(
                        "could not send a request code {code} subscription of {} instruments",
                        batch.len()
                    )),
                    sent,
                ));
            }
            sent.messages += 1;
            sent.instruments += batch.len();
            sent.largest = sent.largest.max(batch.len());
        }
    }

    Ok(sent)
}

pub(crate) fn subscribe_request(code: u16, batch: &[Subscription]) -> String {
    json!({
        "RequestCode": code,
        "InstrumentCount": batch.len(),
        "InstrumentList": batch
            .iter()
            .map(|instrument| json!({
                "ExchangeSegment": instrument.segment.as_str(),
                "SecurityId": instrument.security_id,
            }))
            .collect::<Vec<_>>(),
    })
    .to_string()
}

#[cfg(test)]
#[path = "../../tests/dhan/dhan_ws.rs"]
mod tests;
