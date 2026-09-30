use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::sync::{Notify, watch};

pub(crate) type Frame = Option<Arc<str>>;

pub(crate) struct Hub {
    frames: watch::Sender<Frame>,
    wake: Notify,
    started: AtomicBool,
    builds: AtomicU64,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            frames: watch::Sender::new(None),
            wake: Notify::new(),
            started: AtomicBool::new(false),
            builds: AtomicU64::new(0),
        }
    }
}

impl Hub {
    pub(crate) fn subscribe(&self) -> watch::Receiver<Frame> {
        self.frames.subscribe()
    }

    pub(crate) fn subscribers(&self) -> usize {
        self.frames.receiver_count()
    }

    pub(crate) fn starts(&self) -> bool {
        !self.started.swap(true, Ordering::AcqRel)
    }

    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(crate) async fn woken(&self) {
        self.wake.notified().await;
    }

    pub(crate) fn publish(&self, payload: Arc<str>) {
        self.builds.fetch_add(1, Ordering::Relaxed);
        self.frames.send_replace(Some(payload));
    }

    #[cfg(test)]
    pub(crate) fn builds(&self) -> u64 {
        self.builds.load(Ordering::Relaxed)
    }
}
