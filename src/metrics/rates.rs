use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

#[derive(Debug, Default)]
pub(crate) struct SecondCount {
    second: AtomicI64,
    count: AtomicU64,
    previous: AtomicU64,
}

impl SecondCount {
    pub(crate) fn add(&self, count: u64, second: i64) {
        let at = self.second.load(Ordering::Relaxed);
        if at == second {
            self.count.fetch_add(count, Ordering::Relaxed);
            return;
        }
        let finished = if at + 1 == second {
            self.count.load(Ordering::Relaxed)
        } else {
            0
        };
        self.previous.store(finished, Ordering::Relaxed);
        self.count.store(count, Ordering::Relaxed);
        self.second.store(second, Ordering::Release);
    }

    pub(crate) fn last_second(&self, now_second: i64) -> u64 {
        let at = self.second.load(Ordering::Acquire);
        if at == now_second {
            self.previous.load(Ordering::Relaxed)
        } else if at + 1 == now_second {
            self.count.load(Ordering::Relaxed)
        } else {
            0
        }
    }
}

#[cfg(test)]
#[path = "../../tests/metrics/rates.rs"]
mod tests;
