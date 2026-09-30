use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures_util::SinkExt;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

pub(crate) const DISCONNECT_HEADER: u8 = 50;

#[derive(Debug)]
pub(crate) struct Counted {
    pub(crate) url: String,
    opened: Arc<AtomicUsize>,
    after_the_805: Arc<AtomicUsize>,
    dropped: Arc<Mutex<Vec<usize>>>,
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
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let opened = Arc::new(AtomicUsize::new(0));
    let after_the_805 = Arc::new(AtomicUsize::new(0));
    let dropped: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));

    let counting = Arc::clone(&opened);
    let past = Arc::clone(&after_the_805);
    let refused = Arc::clone(&dropped);
    drop(tokio::spawn(async move {
        let mut held: Vec<tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>> = Vec::new();
        while let Ok((tcp, _)) = listener.accept().await {
            let Ok(socket) = accept_async(tcp).await else {
                continue;
            };
            let at = counting.fetch_add(1, Ordering::SeqCst);
            if !refused.lock().await.is_empty() {
                past.fetch_add(1, Ordering::SeqCst);
            }
            held.push(socket);
            if sixth_drops_the_first && at + 1 > crate::dhan::sockets::DHAN_WEBSOCKETS {
                if let Some(first) = held.first_mut() {
                    drop(
                        first
                            .send(Message::Binary(disconnect_packet(805).into()))
                            .await,
                    );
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
    }
}
