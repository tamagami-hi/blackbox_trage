use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub(crate) const MESSAGES_PER_MINUTE: u64 = 20;
pub(crate) const MESSAGE_GAP: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub(crate) struct Window {
    sent: VecDeque<Instant>,
}

impl Window {
    fn forget(&mut self, now: Instant) {
        while self
            .sent
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= MINUTE)
        {
            self.sent.pop_front();
        }
    }

    pub(crate) fn wait(&mut self, now: Instant) -> Duration {
        self.forget(now);
        let gap = self.sent.back().map_or(Duration::ZERO, |last| {
            MESSAGE_GAP.saturating_sub(now.saturating_duration_since(*last))
        });
        let full = if self.sent.len() as u64 >= MESSAGES_PER_MINUTE {
            self.sent.front().map_or(Duration::ZERO, |oldest| {
                MINUTE.saturating_sub(now.saturating_duration_since(*oldest))
            })
        } else {
            Duration::ZERO
        };
        gap.max(full)
    }

    pub(crate) fn take(&mut self, now: Instant) -> Option<Duration> {
        let wait = self.wait(now);
        if wait.is_zero() {
            self.sent.push_back(now);
            return None;
        }
        Some(wait)
    }

    pub(crate) fn used(&mut self, now: Instant) -> u64 {
        self.forget(now);
        self.sent.len() as u64
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Usage {
    pub(crate) in_last_minute: u64,
    pub(crate) longest_message: Option<u64>,
    pub(crate) failure: Option<String>,
}

#[derive(Debug, Default)]
struct Pacer {
    window: Window,
    longest_message: Option<u64>,
    failure: Option<String>,
}

static PACER: LazyLock<Mutex<Pacer>> = LazyLock::new(Mutex::default);

fn pacer() -> MutexGuard<'static, Pacer> {
    PACER.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) async fn ready() {
    loop {
        let wait = pacer().window.wait(Instant::now());
        if wait.is_zero() {
            return;
        }
        tokio::time::sleep(wait).await;
    }
}

pub(crate) async fn permit() {
    loop {
        let Some(wait) = pacer().window.take(Instant::now()) else {
            return;
        };
        tokio::time::sleep(wait).await;
    }
}

pub(crate) fn delivered(length: u64) {
    let mut held = pacer();
    held.longest_message = Some(held.longest_message.map_or(length, |seen| seen.max(length)));
    held.failure = None;
}

pub(crate) fn failed(detail: String) {
    pacer().failure = Some(detail);
}

pub(crate) fn usage() -> Usage {
    let mut held = pacer();
    Usage {
        in_last_minute: held.window.used(Instant::now()),
        longest_message: held.longest_message,
        failure: held.failure.clone(),
    }
}

#[cfg(test)]
#[path = "../../tests/telegram/pacing.rs"]
mod tests;
