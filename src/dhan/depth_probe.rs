use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt, stream::FuturesUnordered};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::depth_packets::{DeepSide, decode_deep_frame, subscribe_request, unsubscribe_request};
use super::depth_ws::TOO_MANY_CONNECTIONS;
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Ending {
    Disconnect(i16),
    CloseFrame(Option<u16>),
    StreamEnded,
}

impl Ending {
    fn describe(self) -> String {
        match self {
            Self::Disconnect(code) => format!("Dhan's disconnect code {code}"),
            Self::CloseFrame(Some(code)) => {
                format!("a websocket close frame (close frame code {code}, not one of Dhan's)")
            }
            Self::CloseFrame(None) => "a websocket close frame with no code".to_owned(),
            Self::StreamEnded => "the stream ending, with no close frame and no code".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Dropped {
    pub(crate) label: String,
    pub(crate) first: bool,
    pub(crate) ending: Ending,
    pub(crate) after_ms: u128,
}

impl Dropped {
    pub(crate) fn is_the_budget(&self) -> bool {
        self.first || self.ending == Ending::Disconnect(TOO_MANY_CONNECTIONS)
    }

    fn describe(&self) -> String {
        format!(
            "the {} socket ended after {}ms by {}",
            self.label,
            self.after_ms,
            self.ending.describe()
        )
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Row58 {
    Counted(Dropped),
    SixHeld,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Row66 {
    Closed(Dropped),
    KeptOpen,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct FirstBook {
    pub(crate) label: String,
    pub(crate) bid_ms: Option<u128>,
    pub(crate) ask_ms: Option<u128>,
}

#[derive(Debug)]
pub(crate) struct Findings {
    pub(crate) row_58: Row58,
    pub(crate) row_66: Option<Row66>,
    pub(crate) first_books: Vec<FirstBook>,
}

impl Findings {
    pub(crate) fn summary(&self) -> String {
        let row_58 = match &self.row_58 {
            Row58::Counted(dropped) if dropped.first => format!(
                "row 58: Dhan counts the order update socket; with six open, {}",
                dropped.describe()
            ),
            Row58::Counted(dropped) => format!(
                "row 58: with six open, {}. It was not the first socket, which Dhan says a sixth \
                 drops, so the 805 may be a limit on depth sockets alone",
                dropped.describe()
            ),
            Row58::SixHeld => "row 58: six held, which has two readings: Dhan does not count \
                               the order update socket, OR its depth sockets do not share the main \
                               feed's five"
                .to_owned(),
        };
        let row_66 = match &self.row_66 {
            Some(Row66::Closed(dropped)) => format!(
                "row 66: Dhan closes a depth socket carrying nothing; {}",
                dropped.describe()
            ),
            Some(Row66::KeptOpen) => "row 66: Dhan keeps an empty depth socket open".to_owned(),
            None => "row 66: not answered, because the probe stops at the first 805".to_owned(),
        };
        let books = self
            .first_books
            .iter()
            .map(|book| {
                format!(
                    "{}: first bid {}, first ask {}",
                    book.label,
                    after_subscribe(book.bid_ms),
                    after_subscribe(book.ask_ms)
                )
            })
            .collect::<Vec<String>>()
            .join("; ");
        format!(
            "Paste to the planning agent:\n  {row_58}\n  {row_66}\n  first books after each \
             subscribe: {books}\n  The engine's budget of five is safe whichever reading holds, \
             because it never opens a sixth; relaxing it is the operator's call."
        )
    }
}

fn after_subscribe(at: Option<u128>) -> String {
    at.map_or_else(|| "never arrived".to_owned(), |at| format!("{at}ms"))
}

pub(crate) async fn run(probe: &Probe) -> Result<Findings, String> {
    println!(
        "--depth-probe opens Dhan's websockets, prints what it sees and writes nothing. It stops \
         at the first code {TOO_MANY_CONNECTIONS}, because Dhan's annexure says further requests \
         may result in the user being blocked. Every depth socket carries security id {} through \
         the budget holds, so a socket Dhan closes for carrying nothing is not read as the budget.",
        probe.security_id
    );
    let contract = Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: probe.security_id.clone(),
    };
    let mut open: Vec<Held> = vec![connect(&probe.feed_url, "main feed").await?];
    let mut order = connect(&probe.order.url, "order update").await?;
    order
        .socket
        .send(Message::Text(probe.order.login.clone().into()))
        .await
        .map_err(|error| format!("the order update login could not be sent: {error}"))?;
    println!("  the order update login was sent; the token is never printed");
    open.push(order);
    for at in 0..2 {
        open.push(carrying(&probe.depth_url, at, &contract).await?);
    }
    budget_hold(&mut open, probe.hold, "the operator's usual four sockets").await?;

    open.push(carrying(&probe.depth_url, 2, &contract).await?);
    budget_hold(
        &mut open,
        probe.hold,
        "five sockets, the most the engine ever opens",
    )
    .await?;

    println!("opening a sixth socket, which answers row 58");
    open.push(carrying(&probe.depth_url, 3, &contract).await?);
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

async fn carrying(url: &str, at: usize, contract: &Subscription) -> Result<Held, String> {
    let mut held = connect(url, &format!("20-level depth {at}")).await?;
    held.subscribed = Some(Instant::now());
    let request = subscribe_request(std::slice::from_ref(contract));
    if let Err(error) = held.socket.send(Message::Text(request.into())).await {
        println!(
            "  the subscribe on the {} socket could not be sent: {error}",
            held.label
        );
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
