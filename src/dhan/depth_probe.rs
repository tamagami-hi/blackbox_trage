use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt, stream::FuturesUnordered};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::depth_findings::{Dropped, Ending, Findings, FirstBook, Row58, Row66};
use super::depth_packets::{DeepSide, decode_deep_frame, subscribe_request, unsubscribe_request};
use super::depth_ws::TOO_MANY_CONNECTIONS;
use super::dhan_ws::REQUEST_FULL;
use super::feed_packets::{Payload, decode_frame};
use super::instruments::segments::ExchangeSegment;
use super::instruments::subscription::Subscription;
use super::order_stream::Endpoint;

pub(crate) const HOLD: Duration = Duration::from_secs(60);
pub(crate) const EMPTY_HOLD: Duration = Duration::from_secs(300);
pub(crate) const STOP_THE_ENGINE_FIRST: &str = "Stop the engine first: the probe's sockets count \
     against the same Dhan account as the engine's, and a sixth drops the first, which would be \
     the running engine's main feed.";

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
    subscribed: Option<Instant>,
    first_bid_ms: Option<u128>,
    first_ask_ms: Option<u128>,
}

impl Held {
    fn saw(&mut self, data: &[u8]) {
        let Some(subscribed) = self.subscribed else {
            return;
        };
        for packet in decode_deep_frame(data).packets {
            let at = Some(subscribed.elapsed().as_millis());
            match packet.side {
                DeepSide::Bid => self.first_bid_ms = self.first_bid_ms.or(at),
                DeepSide::Ask => self.first_ask_ms = self.first_ask_ms.or(at),
            }
        }
    }
}

pub(crate) async fn run(probe: &Probe) -> Result<Findings, String> {
    println!(
        "--depth-probe opens Dhan's websockets, prints what it sees and writes nothing. It stops \
         at the first code {TOO_MANY_CONNECTIONS}, because Dhan's annexure says further requests \
         may result in the user being blocked. The main feed and every depth socket carry security \
         id {} through the budget holds, so a socket Dhan closes for carrying nothing is not read \
         as the budget.",
        probe.security_id
    );
    let contract = Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: probe.security_id.clone(),
    };
    let feed = super::dhan_ws::subscribe_request(REQUEST_FULL, std::slice::from_ref(&contract));
    let mut open: Vec<Held> = vec![carrying(&probe.feed_url, "main feed", feed, false).await?];
    let mut order = connect(&probe.order.url, "order update").await?;
    order
        .socket
        .send(Message::Text(probe.order.login.clone().into()))
        .await
        .map_err(|error| format!("the order update login could not be sent: {error}"))?;
    println!("  the order update login was sent; the token is never printed");
    open.push(order);
    for at in 0..2 {
        open.push(depth(probe, at, &contract).await?);
    }
    budget_hold(&mut open, probe.hold, "the operator's usual four sockets").await?;

    open.push(depth(probe, 2, &contract).await?);
    budget_hold(
        &mut open,
        probe.hold,
        "five sockets, the most the engine ever opens",
    )
    .await?;

    println!("opening a sixth socket, which answers row 58");
    open.push(depth(probe, 3, &contract).await?);
    let row_58 = match hold(&mut open, probe.hold).await {
        Some(dropped) if dropped.is_the_budget() => Row58::Counted(dropped),
        Some(dropped) => return Err(not_the_budget(&dropped, "six sockets")),
        None => Row58::SixHeld,
    };
    if matches!(row_58, Row58::Counted(_)) {
        println!("  Dhan refused six; the probe stops here and opens nothing more");
        return Ok(Findings {
            row_58,
            row_66: None,
            first_books: first_books(&open),
        });
    }
    println!("  six sockets held with no disconnect");

    let row_66 = hold_one_empty(probe, &mut open, &contract).await?;
    Ok(Findings {
        row_58,
        row_66: Some(row_66),
        first_books: first_books(&open),
    })
}

async fn budget_hold(open: &mut [Held], span: Duration, what: &str) -> Result<(), String> {
    println!("holding {what} for {}s", span.as_secs());
    match hold(open, span).await {
        None => {
            println!("  {what} held with no disconnect");
            Ok(())
        }
        Some(dropped) if dropped.is_the_budget() => Err(refused(&dropped, what)),
        Some(dropped) => Err(not_the_budget(&dropped, what)),
    }
}

async fn hold_one_empty(
    probe: &Probe,
    open: &mut [Held],
    contract: &Subscription,
) -> Result<Row66, String> {
    let Some(emptied) = open.iter_mut().rev().find(|held| held.subscribed.is_some()) else {
        return Err("no depth socket is open to hold empty".to_owned());
    };
    let label = emptied.label.clone();
    emptied
        .socket
        .send(Message::Text(
            unsubscribe_request(std::slice::from_ref(contract)).into(),
        ))
        .await
        .map_err(|error| {
            format!("the unsubscribe on the {label} socket could not be sent: {error}")
        })?;
    emptied.subscribed = None;
    println!(
        "holding the {label} socket empty for {}s, a stage of its own, which answers row 66",
        probe.empty_hold.as_secs()
    );
    let during = "six sockets with one of them empty";
    match hold(open, probe.empty_hold).await {
        None => Ok(Row66::KeptOpen),
        Some(dropped) if dropped.is_the_budget() => Err(refused(&dropped, during)),
        Some(dropped) if dropped.label == label => Ok(Row66::Closed(dropped)),
        Some(dropped) => Err(not_the_budget(&dropped, during)),
    }
}

fn first_books(open: &[Held]) -> Vec<FirstBook> {
    open.iter()
        .filter(|held| held.label.starts_with("20-level"))
        .map(|held| FirstBook {
            label: held.label.clone(),
            bid_ms: held.first_bid_ms,
            ask_ms: held.first_ask_ms,
        })
        .collect()
}

fn refused(dropped: &Dropped, during: &str) -> String {
    format!(
        "{} while the probe held {during}, which is fewer sockets than the engine's budget \
         expects. The probe stops rather than asking again.",
        dropped.describe()
    )
}

fn not_the_budget(dropped: &Dropped, during: &str) -> String {
    format!(
        "{} while the probe held {during}. That is not the budget: only Dhan's \
         {TOO_MANY_CONNECTIONS}, or a drop of the first socket, means too many sockets. The probe \
         stops, because every stage after this one assumes the sockets it opened are still open.",
        dropped.describe()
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
        subscribed: None,
        first_bid_ms: None,
        first_ask_ms: None,
    })
}

async fn depth(probe: &Probe, at: usize, contract: &Subscription) -> Result<Held, String> {
    let request = subscribe_request(std::slice::from_ref(contract));
    carrying(
        &probe.depth_url,
        &format!("20-level depth {at}"),
        request,
        true,
    )
    .await
}

async fn carrying(url: &str, label: &str, request: String, timed: bool) -> Result<Held, String> {
    let mut held = connect(url, label).await?;
    held.subscribed = timed.then(Instant::now);
    if let Err(error) = held.socket.send(Message::Text(request.into())).await {
        println!("  the subscribe on the {label} socket could not be sent: {error}");
    }
    Ok(held)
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
        let Some((at, message)) = seen else {
            continue;
        };
        let ended = |ending: Ending| {
            Some(Dropped {
                label: labels.get(at).map_or("a socket", String::as_str).to_owned(),
                first: at == 0,
                ending,
                after_ms: began.elapsed().as_millis(),
            })
        };
        match message {
            Some(Ok(Message::Binary(data))) => {
                if let Some(code) = disconnect_code(&data) {
                    return ended(Ending::Disconnect(code));
                }
                if let Some(held) = open.get_mut(at) {
                    held.saw(&data);
                }
            }
            Some(Ok(Message::Ping(data))) => {
                if let Some(held) = open.get_mut(at) {
                    drop(held.socket.send(Message::Pong(data)).await);
                }
            }
            Some(Ok(Message::Close(frame))) => {
                return ended(Ending::CloseFrame(frame.map(|frame| u16::from(frame.code))));
            }
            None | Some(Err(_)) => return ended(Ending::StreamEnded),
            Some(Ok(_)) => {}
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
