use std::collections::VecDeque;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::sync::mpsc;

use super::channel::Channel;
use super::{compose, pacing};

const QUEUE_CAPACITY: usize = 256;

static OUTBOUND_ENABLED: AtomicBool = AtomicBool::new(false);
static QUEUE: OnceLock<mpsc::Sender<String>> = OnceLock::new();
static DROPPED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn set_outbound_enabled(enabled: bool) {
    OUTBOUND_ENABLED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn outbound_enabled() -> bool {
    OUTBOUND_ENABLED.load(Ordering::Relaxed)
}

pub(super) fn enqueue(text: String) {
    if !outbound_enabled() || !Channel::is_configured() {
        return;
    }
    let queue = QUEUE.get_or_init(|| {
        let (sender, receiver) = mpsc::channel(QUEUE_CAPACITY);
        drop(tokio::spawn(dispatch(receiver)));
        sender
    });
    if queue.try_send(text).is_err() {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

fn gather(queue: &mut mpsc::Receiver<String>, pending: &mut VecDeque<String>) {
    while let Ok(text) = queue.try_recv() {
        pending.push_back(text);
    }
    let dropped = DROPPED.swap(0, Ordering::Relaxed);
    if dropped > 0 {
        pending.push_back(format!(
            "⚠️ <i>{dropped} notice(s) were dropped because {QUEUE_CAPACITY} were already waiting \
             for Telegram</i>"
        ));
    }
}

async fn dispatch(mut queue: mpsc::Receiver<String>) {
    let mut pending: VecDeque<String> = VecDeque::new();
    loop {
        if pending.is_empty() {
            match queue.recv().await {
                Some(text) => pending.push_back(text),
                None => return,
            }
        }
        pacing::ready().await;
        gather(&mut queue, &mut pending);
        let Some(channel) = Channel::from_env().filter(|_| outbound_enabled()) else {
            pending.clear();
            continue;
        };
        let Some(batch) = compose::coalesce(&mut pending) else {
            continue;
        };
        if let Err(error) = channel.send(&batch).await {
            eprintln!("Telegram notification failed: {error:#}");
        }
    }
}
