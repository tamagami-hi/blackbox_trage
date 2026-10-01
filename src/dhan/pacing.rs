use serde::Serialize;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Duration, Instant, sleep_until};

pub(crate) use super::meters::Ceilings;
use super::meters::Meter;
use crate::metrics::limits::{THROTTLE_PAUSE_EVIDENCE, THROTTLE_PAUSE_SECONDS};

pub(crate) const TICKET_CAPACITY: usize = 64;

const MARGIN_BUCKET_EVIDENCE: &str = "margincalculator-as-non-trading-per-dhan-support-unverified";

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bucket {
    Order,
    Data,
    Quote,
    NonTrading,
    HelperQuote,
    HelperNonTrading,
}

impl Bucket {
    pub(crate) const ALL: [Self; 6] = [
        Self::Order,
        Self::Data,
        Self::Quote,
        Self::NonTrading,
        Self::HelperQuote,
        Self::HelperNonTrading,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Order => "order",
            Self::Data => "data",
            Self::Quote => "quote",
            Self::NonTrading => "non-trading",
            Self::HelperQuote => "helper quote",
            Self::HelperNonTrading => "helper non-trading",
        }
    }

    pub(crate) const fn pauses_on_throttle(self) -> bool {
        matches!(
            self,
            Self::Quote | Self::NonTrading | Self::HelperQuote | Self::HelperNonTrading
        )
    }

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
    Spare,
}

struct Ticket {
    bucket: Bucket,
    priority: Priority,
    reply: oneshot::Sender<()>,
}

#[derive(Debug)]
enum Message {
    Asked(Ticket),
    Throttled(Bucket),
}

pub(crate) const fn pause() -> Duration {
    Duration::from_secs(THROTTLE_PAUSE_SECONDS)
}

pub(crate) const fn pause_evidence() -> &'static str {
    THROTTLE_PAUSE_EVIDENCE
}

#[derive(Clone, Debug)]
pub(crate) struct Pacer {
    tickets: mpsc::Sender<Message>,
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
            .send(Message::Asked(Ticket {
                bucket,
                priority,
                reply,
            }))
            .await
            .is_err()
        {
            return false;
        }
        answer.await.is_ok()
    }

    pub(crate) async fn permit_within(
        &self,
        bucket: Bucket,
        priority: Priority,
        within: Duration,
    ) -> bool {
        tokio::time::timeout(within, self.permit(bucket, priority))
            .await
            .unwrap_or(false)
    }

    pub(crate) async fn note_throttled(&self, bucket: Bucket) {
        super::usage::note_throttled(bucket);
        if bucket.pauses_on_throttle() {
            let _sent = self.tickets.send(Message::Throttled(bucket)).await;
        }
    }
}

#[derive(Debug)]
pub(crate) struct Scheduler {
    ceilings: Ceilings,
    queue: mpsc::Receiver<Message>,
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

    let absorb = |message: Message,
                  waiting: &mut Vec<Ticket>,
                  meters: &mut Vec<(Bucket, Meter)>| match message {
        Message::Asked(ticket) => waiting.push(ticket),
        Message::Throttled(bucket) => {
            if let Some((_, meter)) = meters.iter_mut().find(|(held, _)| *held == bucket) {
                meter.pause_until(Instant::now() + pause());
            }
        }
    };

    loop {
        if waiting.is_empty() {
            if !open {
                return;
            }
            match queue.recv().await {
                Some(first) => absorb(first, &mut waiting, &mut meters),
                None => return,
            }
        }
        while let Ok(next) = queue.try_recv() {
            absorb(next, &mut waiting, &mut meters);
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
                    Some(next) => absorb(next, &mut waiting, &mut meters),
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
    for priority in [Priority::Critical, Priority::Background, Priority::Spare] {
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
