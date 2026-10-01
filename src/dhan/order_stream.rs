use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::sync::watch;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::orders::updates::{OrderUpdate, Streamed, read_stream};
use super::socket_admission::Admits;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Mode;

pub(crate) const ORDER_STREAM_URL_UNVERIFIED: &str = "wss://api-order-update.dhan.co";
pub(crate) const ORDER_STREAM_EVIDENCE: &str = "order-stream-endpoint-unverified";

const LOGIN_MESSAGE_CODE: u16 = 42;
const RECONNECT_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Endpoint {
    pub(crate) url: String,
    pub(crate) login: String,
}

impl Endpoint {
    pub(crate) fn dhan(client_id: &str, access_token: &str) -> Self {
        Self {
            url: ORDER_STREAM_URL_UNVERIFIED.to_owned(),
            login: json!({
                "LoginReq": {
                    "MsgCode": LOGIN_MESSAGE_CODE,
                    "ClientId": client_id,
                    "Token": access_token,
                },
                "UserType": "SELF",
            })
            .to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Want {
    Closed,
    Open,
    Tail(Duration),
    Close,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Lifetime {
    open: bool,
    idle_since: Option<Instant>,
}

impl Lifetime {
    pub(crate) fn want(&mut self, in_flight: usize, now: Instant, tail: Duration) -> Want {
        if in_flight > 0 {
            self.open = true;
            self.idle_since = None;
            return Want::Open;
        }
        if !self.open {
            return Want::Closed;
        }
        let since = *self.idle_since.get_or_insert(now);
        match tail.checked_sub(now.saturating_duration_since(since)) {
            Some(left) if !left.is_zero() => Want::Tail(left),
            _ => {
                self.open = false;
                self.idle_since = None;
                Want::Close
            }
        }
    }

    pub(crate) fn heard(&mut self, now: Instant) {
        if self.idle_since.is_some() {
            self.idle_since = Some(now);
        }
    }

    pub(crate) fn dropped(&mut self) {
        self.open = false;
        self.idle_since = None;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Ended {
    TailExpired,
    Dropped,
    Gone,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Standing {
    Opened,
    ClosedCleanly,
    Held,
}

struct ClosedOnDrop<'reporter, Report: Fn(Standing)> {
    report: &'reporter Report,
}

impl<Report: Fn(Standing)> Drop for ClosedOnDrop<'_, Report> {
    fn drop(&mut self) {
        (self.report)(Standing::ClosedCleanly);
    }
}

pub(crate) fn wanted(exposure: &Exposure) -> usize {
    exposure.orders_in_flight + usize::from(exposure.mode == Mode::Live)
}

pub(crate) async fn run(
    endpoint: Endpoint,
    mut tail: watch::Receiver<Duration>,
    mut exposure: watch::Receiver<Arc<Exposure>>,
    admits: Arc<dyn Admits>,
    forward: impl Fn(&str, Option<OrderUpdate>) + Send,
    report: impl Fn(String) + Send,
    standing: impl Fn(Standing) + Send,
) {
    let _closing = ClosedOnDrop { report: &standing };
    let mut lifetime = Lifetime::default();
    loop {
        let in_flight = wanted(&exposure.borrow_and_update());
        let honouring = *tail.borrow_and_update();
        let wanted_now = lifetime.want(in_flight, Instant::now(), honouring);
        if wanted_now == Want::Closed {
            tokio::select! {
                changed = exposure.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                changed = tail.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
            }
            continue;
        }
        match serve(
            &endpoint,
            &mut lifetime,
            &mut exposure,
            &mut tail,
            admits.as_ref(),
            &forward,
            &standing,
        )
        .await
        {
            Ok(Ended::TailExpired) => standing(Standing::ClosedCleanly),
            Ok(Ended::Gone) => {
                standing(Standing::ClosedCleanly);
                return;
            }
            Ok(Ended::Dropped) => {
                standing(Standing::Held);
                lifetime.dropped();
                report("the order update stream dropped while it was wanted".to_owned());
                tokio::time::sleep(RECONNECT_WAIT).await;
            }
            Err(detail) => {
                standing(Standing::Held);
                lifetime.dropped();
                report(format!(
                    "the order update stream could not open ({ORDER_STREAM_EVIDENCE}): {detail}"
                ));
                tokio::time::sleep(RECONNECT_WAIT).await;
            }
        }
    }
}

async fn serve(
    endpoint: &Endpoint,
    lifetime: &mut Lifetime,
    exposure: &mut watch::Receiver<Arc<Exposure>>,
    tail: &mut watch::Receiver<Duration>,
    admits: &dyn Admits,
    forward: &impl Fn(&str, Option<OrderUpdate>),
    standing: &impl Fn(Standing),
) -> Result<Ended, String> {
    let admitted = admits.admit().await;
    let (mut socket, _) = connect_async(endpoint.url.as_str())
        .await
        .map_err(|error| format!("{error}"))?;
    standing(Standing::Opened);
    drop(admitted);
    socket
        .send(Message::Text(endpoint.login.clone().into()))
        .await
        .map_err(|error| format!("the login could not be sent: {error}"))?;
    let mut heard = exposure.borrow().matched_updates;
    loop {
        let in_flight = wanted(&exposure.borrow());
        let honouring = *tail.borrow_and_update();
        let wait = match lifetime.want(in_flight, Instant::now(), honouring) {
            Want::Close | Want::Closed => {
                drop(socket.close(None).await);
                return Ok(Ended::TailExpired);
            }
            Want::Open => None,
            Want::Tail(left) => Some(left),
        };
        tokio::select! {
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => match read_stream(text.as_str()) {
                    Streamed::Update(update) => forward(text.as_str(), Some(*update)),
                    Streamed::Other => forward(text.as_str(), None),
                    Streamed::Unreadable(detail) => {
                        eprintln!("an order stream message could not be read: {detail}");
                        forward(text.as_str(), None);
                    }
                },
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return Ok(Ended::Dropped),
                Some(Ok(_)) => {}
            },
            changed = exposure.changed() => {
                if changed.is_err() {
                    return Ok(Ended::Gone);
                }
                let matched = exposure.borrow().matched_updates;
                if matched != heard {
                    heard = matched;
                    lifetime.heard(Instant::now());
                }
            }
            changed = tail.changed() => {
                if changed.is_err() {
                    return Ok(Ended::Gone);
                }
            }
            () = tokio::time::sleep(wait.unwrap_or(RECONNECT_WAIT)), if wait.is_some() => {}
        }
    }
}

pub(crate) async fn probe(endpoint: &Endpoint, listen: Duration) -> Result<(), String> {
    println!(
        "opening {} ({ORDER_STREAM_EVIDENCE}); this places nothing",
        endpoint.url
    );
    let began = Instant::now();
    let (mut socket, response) = connect_async(endpoint.url.as_str())
        .await
        .map_err(|error| format!("the socket did not open: {error}"))?;
    println!("  connected: HTTP {}", response.status());
    socket
        .send(Message::Text(endpoint.login.clone().into()))
        .await
        .map_err(|error| format!("the login could not be sent: {error}"))?;
    println!("  login sent with this session's client id; the token is never printed");
    let deadline = tokio::time::sleep(listen);
    tokio::pin!(deadline);
    let mut heard = 0_usize;
    loop {
        tokio::select! {
            () = &mut deadline => {
                println!(
                    "  still open {} s after the login with {heard} message(s): the endpoint \
                     accepts this session, which is evidence, not proof, until an order streams",
                    listen.as_secs()
                );
                drop(socket.close(None).await);
                return Ok(());
            }
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    heard += 1;
                    let clipped: String = text.chars().take(240).collect();
                    println!("  message {heard}: {clipped}");
                }
                Some(Ok(Message::Close(frame))) => {
                    return Err(format!(
                        "Dhan closed the socket {} ms after it opened: {frame:?}",
                        began.elapsed().as_millis()
                    ));
                }
                None | Some(Err(_)) => {
                    return Err(format!(
                        "the socket dropped {} ms after it opened",
                        began.elapsed().as_millis()
                    ));
                }
                Some(Ok(_)) => {}
            },
        }
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/order_stream.rs"]
mod tests;
