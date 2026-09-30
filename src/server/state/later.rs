use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};

use super::Snapshot;

pub(crate) type Change = Box<dyn FnOnce(&mut Snapshot) + Send>;

pub(crate) struct Later {
    sender: mpsc::Sender<Change>,
    receiver: Mutex<mpsc::Receiver<Change>>,
    pending: AtomicUsize,
}

impl Default for Later {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver: Mutex::new(receiver),
            pending: AtomicUsize::new(0),
        }
    }
}

impl Later {
    pub(crate) fn push(&self, change: Change) {
        self.pending.fetch_add(1, Ordering::Release);
        if self.sender.send(change).is_err() {
            self.pending.fetch_sub(1, Ordering::Release);
        }
    }

    pub(crate) fn pending(&self) -> bool {
        self.waiting() > 0
    }

    pub(crate) fn waiting(&self) -> u64 {
        self.pending.load(Ordering::Acquire) as u64
    }

    pub(crate) fn apply(&self, snapshot: &mut Snapshot) {
        let receiver = self.receiver.lock().unwrap_or_else(PoisonError::into_inner);
        for change in receiver.try_iter() {
            self.pending.fetch_sub(1, Ordering::Release);
            change(snapshot);
        }
    }
}
