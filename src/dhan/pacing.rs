use std::collections::VecDeque;

use serde::Serialize;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Duration, Instant, sleep_until};

use crate::metrics::limits::{
    DATA_PER_DAY, DATA_PER_SECOND, NON_TRADING_PER_SECOND, ORDERS_PER_DAY, ORDERS_PER_HOUR,
    ORDERS_PER_MINUTE, ORDERS_PER_SECOND, QUOTE_GUARD_MILLIS, QUOTES_PER_SECOND,
};

pub(crate) const TICKET_CAPACITY: usize = 64;

const MARGIN_BUCKET_EVIDENCE: &str = "margincalculator-as-non-trading-per-dhan-support-unverified";

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bucket {
    Order,
    Data,
    Quote,
    NonTrading,
}

impl Bucket {
    pub(crate) const ALL: [Self; 4] = [Self::Order, Self::Data, Self::Quote, Self::NonTrading];

    pub(crate) const fn of_margin_calculator() -> Self {
        Self::NonTrading
    }

    pub(crate) const fn margin_bucket_evidence() -> &'static str {
        MARGIN_BUCKET_EVIDENCE
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Priority {
    Critical,
    Background,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Window {
    per_second: u64,
    per_minute: Option<u64>,
    per_hour: Option<u64>,
    per_day: Option<u64>,
    background_per_second: u64,
    guard_millis: u64,
}

impl Window {
    pub(crate) const fn new(
        per_second: u64,
        per_minute: Option<u64>,
        per_hour: Option<u64>,
        per_day: Option<u64>,
        background_per_second: u64,
    ) -> Option<Self> {
        if per_second == 0 || background_per_second >= per_second {
            return None;
        }
        Some(Self {
            per_second,
            per_minute,
            per_hour,
            per_day,
            background_per_second,
            guard_millis: 0,
        })
    }

    pub(crate) const fn guarded(self, guard_millis: u64) -> Self {
        Self {
            guard_millis,
            ..self
        }
    }

    const fn second(&self) -> Duration {
        Duration::from_millis(1_000 + self.guard_millis)
    }

    const fn longest(&self) -> Duration {
        if self.per_day.is_some() {
            Duration::from_secs(86_400)
        } else if self.per_hour.is_some() {
            Duration::from_secs(3_600)
        } else if self.per_minute.is_some() {
            Duration::from_secs(60)
        } else {
            self.second()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ceilings {
    order: Window,
    data: Window,
    quote: Window,
    non_trading: Window,
}

impl Ceilings {
    pub(crate) fn documented() -> Option<Self> {
        Some(Self {
            order: Window::new(
                ORDERS_PER_SECOND,
                Some(ORDERS_PER_MINUTE),
                Some(ORDERS_PER_HOUR),
                Some(ORDERS_PER_DAY),
                ORDERS_PER_SECOND / 2,
            )?,
            data: Window::new(DATA_PER_SECOND, None, None, Some(DATA_PER_DAY), 2)?,
            quote: Window::new(QUOTES_PER_SECOND, None, None, None, 0)?.guarded(QUOTE_GUARD_MILLIS),
            non_trading: Window::new(NON_TRADING_PER_SECOND, None, None, None, 8)?,
        })
    }

    #[cfg(test)]
    pub(crate) fn with_order_window(order: Window) -> Self {
        Self {
            order,
            ..Self::documented().expect("the documented ceilings are consistent")
        }
    }

    const fn window(&self, bucket: Bucket) -> Window {
        match bucket {
            Bucket::Order => self.order,
            Bucket::Data => self.data,
            Bucket::Quote => self.quote,
            Bucket::NonTrading => self.non_trading,
        }
    }

    const fn reserves_none(&self, bucket: Bucket) -> bool {
        self.window(bucket).background_per_second == 0
    }
}

struct Ticket {
    bucket: Bucket,
    priority: Priority,
    reply: oneshot::Sender<()>,
}

#[derive(Clone, Debug)]
pub(crate) struct Pacer {
    tickets: mpsc::Sender<Ticket>,
    ceilings: Ceilings,
}

impl std::fmt::Debug for Ticket {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Ticket")
            .field("bucket", &self.bucket)
            .field("priority", &self.priority)
            .finish_non_exhaustive()
    }
}

impl Pacer {
    pub(crate) fn new(ceilings: Ceilings) -> (Self, Scheduler) {
        let (tickets, queue) = mpsc::channel(TICKET_CAPACITY);
        (Self { tickets, ceilings }, Scheduler { ceilings, queue })
    }

    pub(crate) async fn permit(&self, bucket: Bucket, priority: Priority) -> bool {
        if priority == Priority::Background && self.ceilings.reserves_none(bucket) {
            return false;
        }
        let (reply, answer) = oneshot::channel();
        if self
            .tickets
            .send(Ticket {
                bucket,
                priority,
                reply,
            })
            .await
            .is_err()
        {
            return false;
        }
        answer.await.is_ok()
    }
}

#[derive(Debug)]
struct Meter {
    window: Window,
    grants: VecDeque<Instant>,
    background: VecDeque<Instant>,
}

impl Meter {
    fn of(window: Window) -> Self {
        Self {
            window,
            grants: VecDeque::new(),
            background: VecDeque::new(),
        }
    }

    fn prune(&mut self, now: Instant) {
        let horizon = self.window.longest();
        while self
            .grants
            .front()
            .is_some_and(|at| now.duration_since(*at) >= horizon)
        {
            self.grants.pop_front();
        }
        while self
            .background
            .front()
            .is_some_and(|at| now.duration_since(*at) >= self.window.second())
        {
            self.background.pop_front();
        }
    }

    fn ready_at(&self, now: Instant, priority: Priority) -> Option<Instant> {
        let mut blocked_until: Option<Instant> = None;
        let mut consider = |span: Duration, cap: u64, log: &VecDeque<Instant>| {
            let inside: Vec<Instant> = log
                .iter()
                .copied()
                .filter(|at| now.duration_since(*at) < span)
                .collect();
            if inside.len() as u64 >= cap {
                let releases = inside
                    .len()
                    .saturating_sub(cap as usize)
                    .min(inside.len().saturating_sub(1));
                if let Some(oldest) = inside.get(releases) {
                    let at = *oldest + span;
                    blocked_until = Some(blocked_until.map_or(at, |held: Instant| held.max(at)));
                }
            }
        };

        consider(self.window.second(), self.window.per_second, &self.grants);
        if priority == Priority::Background {
            consider(
                self.window.second(),
                self.window.background_per_second,
                &self.background,
            );
        }
        if let Some(cap) = self.window.per_minute {
            consider(Duration::from_secs(60), cap, &self.grants);
        }
        if let Some(cap) = self.window.per_hour {
            consider(Duration::from_secs(3_600), cap, &self.grants);
        }
        if let Some(cap) = self.window.per_day {
            consider(Duration::from_secs(86_400), cap, &self.grants);
        }
        blocked_until
    }

    fn grant(&mut self, now: Instant, priority: Priority) {
        self.grants.push_back(now);
        if priority == Priority::Background {
            self.background.push_back(now);
        }
    }
}

#[derive(Debug)]
pub(crate) struct Scheduler {
    ceilings: Ceilings,
    queue: mpsc::Receiver<Ticket>,
}

pub(crate) async fn run(scheduler: Scheduler) {
    let Scheduler {
        ceilings,
        mut queue,
    } = scheduler;
    let mut meters: Vec<(Bucket, Meter)> = Bucket::ALL
        .iter()
        .map(|bucket| (*bucket, Meter::of(ceilings.window(*bucket))))
        .collect();
    let mut waiting: Vec<Ticket> = Vec::new();
    let mut open = true;

    loop {
        if waiting.is_empty() {
            if !open {
                return;
            }
            match queue.recv().await {
                Some(first) => waiting.push(first),
                None => return,
            }
        }
        while let Ok(next) = queue.try_recv() {
            waiting.push(next);
        }

        let now = Instant::now();
        for (_, meter) in &mut meters {
            meter.prune(now);
        }

        if let Some(at) = servable(&waiting, &meters, now) {
            let ticket = waiting.remove(at);
            if ticket.reply.send(()).is_err() {
                continue;
            }
            super::usage::note_grant(ticket.bucket);
            if let Some((_, meter)) = meters
                .iter_mut()
                .find(|(bucket, _)| *bucket == ticket.bucket)
            {
                meter.grant(now, ticket.priority);
            }
            continue;
        }

        let Some(until) = soonest(&waiting, &meters, now) else {
            continue;
        };
        if open {
            tokio::select! {
                biased;
                arrived = queue.recv() => match arrived {
                    Some(next) => waiting.push(next),
                    None => open = false,
                },
                () = sleep_until(until) => {}
            }
        } else {
            sleep_until(until).await;
        }
    }
}

fn servable(waiting: &[Ticket], meters: &[(Bucket, Meter)], now: Instant) -> Option<usize> {
    for priority in [Priority::Critical, Priority::Background] {
        let found = waiting.iter().position(|ticket| {
            ticket.priority == priority
                && meters
                    .iter()
                    .find(|(bucket, _)| *bucket == ticket.bucket)
                    .is_none_or(|(_, meter)| meter.ready_at(now, priority).is_none())
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

fn soonest(waiting: &[Ticket], meters: &[(Bucket, Meter)], now: Instant) -> Option<Instant> {
    waiting
        .iter()
        .filter_map(|ticket| {
            meters
                .iter()
                .find(|(bucket, _)| *bucket == ticket.bucket)
                .and_then(|(_, meter)| meter.ready_at(now, ticket.priority))
        })
        .min()
        .map(|at| at.max(now + Duration::from_millis(1)))
}

#[cfg(test)]
#[path = "../../tests/dhan/pacing.rs"]
mod tests;
