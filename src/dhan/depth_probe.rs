use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt, stream::FuturesUnordered};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::depth_packets::{DeepSide, decode_deep_frame, subscribe_request};
use super::depth_ws::TOO_MANY_CONNECTIONS;
use super::feed_packets::{Payload, decode_frame};
use super::instruments::segments::ExchangeSegment;
use super::instruments::subscription::Subscription;
use super::order_stream::Endpoint;

pub(crate) const HOLD: Duration = Duration::from_secs(60);
pub(crate) const EMPTY_HOLD: Duration = Duration::from_secs(300);

pub(crate) struct Probe {
    pub(crate) feed_url: String,
    pub(crate) depth_url: String,
    pub(crate) order: Endpoint,
    pub(crate) security_id: String,
    pub(crate) hold: Duration,
    pub(crate) empty_hold: Duration,
}

struct Held {
    label: String,
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

#[derive(Debug)]
struct Dropped {
    label: String,
    code: Option<i16>,
    after_ms: u128,
}

pub(crate) async fn run(probe: &Probe) -> Result<(), String> {
    println!(
        "--depth-probe opens Dhan's websockets, prints what it sees and writes nothing. It stops \
         at the first code {TOO_MANY_CONNECTIONS}, because Dhan's annexure says further requests \
         may result in the user being blocked."
    );
    let mut open: Vec<Held> = Vec::new();

    open.push(connect(&probe.feed_url, "main feed").await?);
    let mut order = connect(&probe.order.url, "order update").await?;
    order
        .socket
        .send(Message::Text(probe.order.login.clone().into()))
        .await
        .map_err(|error| format!("the order update login could not be sent: {error}"))?;
    println!("  the order update login was sent; the token is never printed");
    open.push(order);
    for at in 0..2 {
        open.push(connect(&probe.depth_url, &format!("20-level depth {at}")).await?);
    }

    println!(
        "holding the operator's usual four sockets for {}s",
        probe.hold.as_secs()
    );
    if let Some(dropped) = hold(&mut open, probe.hold).await {
        return Err(refused(&dropped, "the usual four sockets"));
    }
    println!("  four sockets held with no disconnect");

    open.push(connect(&probe.depth_url, "20-level depth 2").await?);
    println!(
        "holding five sockets, the most the engine ever opens, for {}s",
        probe.hold.as_secs()
    );
    if let Some(dropped) = hold(&mut open, probe.hold).await {
        return Err(refused(&dropped, "five sockets"));
    }
    println!("  five sockets held with no disconnect");

    println!("opening a sixth socket, which answers row 58");
    open.push(connect(&probe.depth_url, "20-level depth 3").await?);
    match hold(&mut open, probe.hold).await {
        Some(dropped) => {
            println!(
                "  ROW 58 ANSWERED: Dhan counts the order update socket. It dropped the {} after \
                 {}ms{}",
                dropped.label,
                dropped.after_ms,
                dropped
                    .code
                    .map_or_else(String::new, |code| format!(" with code {code}"))
            );
            println!("  the probe stops here and opens nothing more");
            return Ok(());
        }
        None => println!(
            "  ROW 58 ANSWERED: six sockets held, so Dhan does not count the order update socket"
        ),
    }

    let empty = open.len() - 1;
    println!(
        "holding depth socket {empty} empty for {}s, which answers row 66",
        probe.empty_hold.as_secs()
    );
    match hold(&mut open, probe.empty_hold).await {
        Some(dropped) => println!(
            "  ROW 66 ANSWERED: Dhan closed the {} after {}ms with nothing subscribed",
            dropped.label, dropped.after_ms
        ),
        None => println!("  ROW 66 ANSWERED: Dhan keeps an empty depth socket open"),
    }

    subscribe_and_time(probe, &mut open).await
}

async fn subscribe_and_time(probe: &Probe, open: &mut [Held]) -> Result<(), String> {
    let Some(held) = open
        .iter_mut()
        .find(|held| held.label.starts_with("20-level"))
    else {
        return Err("no depth socket is open to subscribe on".to_owned());
    };
    let instrument = Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: probe.security_id.clone(),
    };
    let asked = Instant::now();
    held.socket
        .send(Message::Text(
            subscribe_request(std::slice::from_ref(&instrument)).into(),
        ))
        .await
        .map_err(|error| format!("the subscribe could not be sent: {error}"))?;
    println!("subscribed {} on {}", probe.security_id, held.label);

    let mut bid: Option<u128> = None;
    let mut ask: Option<u128> = None;
    let deadline = tokio::time::sleep(probe.hold);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            () = &mut deadline => break,
            message = held.socket.next() => match message {
                Some(Ok(Message::Binary(data))) => {
                    let frame = decode_deep_frame(&data);
                    if let Some(code) = frame.disconnect {
                        return Err(format!("Dhan disconnected the depth socket with code {code}"));
                    }
                    for packet in &frame.packets {
                        let at = asked.elapsed().as_millis();
                        match packet.side {
                            DeepSide::Bid => bid = bid.or(Some(at)),
                            DeepSide::Ask => ask = ask.or(Some(at)),
                        }
                    }
                    if bid.is_some() && ask.is_some() {
                        break;
                    }
                }
                Some(Ok(Message::Ping(data))) => {
                    drop(held.socket.send(Message::Pong(data)).await);
                }
                Some(Ok(_)) => {}
                None | Some(Err(_)) => break,
            },
        }
    }
    println!(
        "  first bid {}, first ask {}",
        bid.map_or_else(|| "never arrived".to_owned(), |at| format!("{at}ms")),
        ask.map_or_else(|| "never arrived".to_owned(), |at| format!("{at}ms"))
    );
    Ok(())
}

fn refused(dropped: &Dropped, during: &str) -> String {
    format!(
        "Dhan dropped the {} after {}ms{} while the probe held {during}, which is fewer sockets \
         than the engine's budget expects. The probe stops rather than asking again.",
        dropped.label,
        dropped.after_ms,
        dropped
            .code
            .map_or_else(String::new, |code| format!(" with code {code}"))
    )
}

async fn connect(url: &str, label: &str) -> Result<Held, String> {
    let began = Instant::now();
    let (socket, response) = connect_async(url)
        .await
        .map_err(|error| format!("the {label} socket would not open: {error}"))?;
    println!(
        "opened the {label} socket in {}ms: HTTP {}",
        began.elapsed().as_millis(),
        response.status()
    );
    Ok(Held {
        label: label.to_owned(),
        socket,
    })
}

async fn hold(open: &mut [Held], span: Duration) -> Option<Dropped> {
    let began = Instant::now();
    let deadline = tokio::time::sleep(span);
    tokio::pin!(deadline);
    let labels: Vec<String> = open.iter().map(|held| held.label.clone()).collect();
    loop {
        let seen = {
            let mut waiting = FuturesUnordered::new();
            for (at, held) in open.iter_mut().enumerate() {
                waiting.push(async move { (at, held.socket.next().await) });
            }
            tokio::select! {
                () = &mut deadline => return None,
                seen = waiting.next() => seen,
            }
        };
        if let Some((at, message)) = seen {
            let label = labels.get(at).map_or("a socket", String::as_str).to_owned();
            {
                match message {
                    Some(Ok(Message::Binary(data))) => {
                        if let Some(code) = disconnect_code(&data) {
                            return Some(Dropped {
                                label,
                                code: Some(code),
                                after_ms: began.elapsed().as_millis(),
                            });
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        if let Some(held) = open.get_mut(at) {
                            drop(held.socket.send(Message::Pong(data)).await);
                        }
                    }
                    Some(Ok(Message::Close(frame))) => {
                        return Some(Dropped {
                            label,
                            code: frame.map(|frame| u16::from(frame.code) as i16),
                            after_ms: began.elapsed().as_millis(),
                        });
                    }
                    None | Some(Err(_)) => {
                        return Some(Dropped {
                            label,
                            code: None,
                            after_ms: began.elapsed().as_millis(),
                        });
                    }
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

fn disconnect_code(data: &[u8]) -> Option<i16> {
    decode_deep_frame(data).disconnect.or_else(|| {
        decode_frame(data).packets.iter().find_map(|packet| {
            if let Payload::Disconnect { reason } = packet.payload {
                Some(reason)
            } else {
                None
            }
        })
    })
}

#[cfg(test)]
#[path = "../../tests/dhan/depth_probe.rs"]
mod tests;
