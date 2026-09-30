use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, mpsc};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{
    Callback, ErrorResponse, Request, Response,
};
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::{WebSocketStream, accept_hdr_async};

pub(crate) const DISCONNECT_HEADER: u8 = 50;
pub(crate) const DEPTH_PATH: &str = "/depth";
pub(crate) const FEED_PATH: &str = "/feed";

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Behaviour {
    pub(crate) sixth_drops_the_first: bool,
    pub(crate) closes_a_socket_carrying_nothing_after: Option<Duration>,
}

struct PathOf<'a>(&'a mut String);

impl Callback for PathOf<'_> {
    fn on_request(self, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
        *self.0 = request.uri().path().to_owned();
        Ok(response)
    }
}

#[derive(Debug)]
pub(crate) struct Counted {
    pub(crate) url: String,
    opened: Arc<AtomicUsize>,
    after_the_805: Arc<AtomicUsize>,
    dropped: Arc<Mutex<Vec<usize>>>,
    closed_empty: Arc<Mutex<Vec<usize>>>,
}

impl Counted {
    pub(crate) fn opened(&self) -> usize {
        self.opened.load(Ordering::SeqCst)
    }

    pub(crate) fn opened_after_the_805(&self) -> usize {
        self.after_the_805.load(Ordering::SeqCst)
    }

    pub(crate) async fn dropped(&self) -> Vec<usize> {
        self.dropped.lock().await.clone()
    }

    pub(crate) async fn closed_empty(&self) -> Vec<usize> {
        self.closed_empty.lock().await.clone()
    }
}

pub(crate) fn disconnect_packet(code: i16) -> Vec<u8> {
    let mut frame = Vec::with_capacity(12);
    frame.push(DISCONNECT_HEADER);
    frame.extend_from_slice(&0i16.to_le_bytes());
    frame.push(0);
    frame.extend_from_slice(&0i32.to_le_bytes());
    frame.extend_from_slice(&code.to_le_bytes());
    frame.extend_from_slice(&0i16.to_le_bytes());
    frame
}

pub(crate) async fn dhan_counting_to_five(sixth_drops_the_first: bool) -> Counted {
    dhan(Behaviour {
        sixth_drops_the_first,
        ..Behaviour::default()
    })
    .await
}

pub(crate) async fn dhan(behaviour: Behaviour) -> Counted {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let opened = Arc::new(AtomicUsize::new(0));
    let after_the_805 = Arc::new(AtomicUsize::new(0));
    let dropped: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let closed_empty: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));

    let counting = Arc::clone(&opened);
    let past = Arc::clone(&after_the_805);
    let refused = Arc::clone(&dropped);
    let emptied = Arc::clone(&closed_empty);
    drop(tokio::spawn(async move {
        let mut told: Vec<mpsc::UnboundedSender<i16>> = Vec::new();
        while let Ok((tcp, _)) = listener.accept().await {
            let mut path = String::new();
            let Ok(socket) = accept_hdr_async(tcp, PathOf(&mut path)).await else {
                continue;
            };
            let at = counting.fetch_add(1, Ordering::SeqCst);
            if !refused.lock().await.is_empty() {
                past.fetch_add(1, Ordering::SeqCst);
            }
            let (tell, heard) = mpsc::unbounded_channel();
            told.push(tell);
            let empty_after = behaviour
                .closes_a_socket_carrying_nothing_after
                .filter(|_| path == DEPTH_PATH || path == FEED_PATH);
            drop(tokio::spawn(serve(
                socket,
                heard,
                empty_after,
                at,
                Arc::clone(&emptied),
            )));
            if behaviour.sixth_drops_the_first && at + 1 > crate::dhan::sockets::DHAN_WEBSOCKETS {
                if let Some(first) = told.first() {
                    let _ = first.send(805);
                }
                refused.lock().await.push(0);
            }
        }
    }));

    Counted {
        url,
        opened,
        after_the_805,
        dropped,
        closed_empty,
    }
}

async fn serve(
    mut socket: WebSocketStream<TcpStream>,
    mut heard: mpsc::UnboundedReceiver<i16>,
    empty_after: Option<Duration>,
    at: usize,
    emptied: Arc<Mutex<Vec<usize>>>,
) {
    let mut empty_since = Some(Instant::now());
    loop {
        let closes_at = empty_after
            .zip(empty_since)
            .map(|(after, since)| since + after);
        tokio::select! {
            () = until(closes_at) => {
                drop(
                    socket
                        .close(Some(CloseFrame {
                            code: CloseCode::Normal,
                            reason: "".into(),
                        }))
                        .await,
                );
                emptied.lock().await.push(at);
                return;
            }
            code = heard.recv() => {
                let Some(code) = code else {
                    return;
                };
                drop(socket.send(Message::Binary(disconnect_packet(code).into())).await);
            }
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => match request_code(&text).and_then(carries) {
                    Some(true) => empty_since = None,
                    Some(false) => empty_since = Some(Instant::now()),
                    None => {}
                },
                Some(Ok(_)) => {}
                None | Some(Err(_)) => return,
            },
        }
    }
}

async fn until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

fn carries(code: i64) -> Option<bool> {
    match code {
        15 | 17 | 21 | 23 => Some(true),
        16 | 18 | 22 | 24 => Some(false),
        _ => None,
    }
}

fn request_code(text: &str) -> Option<i64> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()?
        .get("RequestCode")?
        .as_i64()
}
