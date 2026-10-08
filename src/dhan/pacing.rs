use std::sync::Arc;

use serde::Serialize;
use tokio::sync::{mpsc, oneshot, watch};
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
pub(crate) struct Choice {
    first: Bucket,
    second: Option<Bucket>,
}

impl Choice {
    pub(crate) const fn of(bucket: Bucket) -> Self {
        Self {
            first: bucket,
            second: None,
        }
    }

    pub(crate) const fn either(first: Bucket, second: Bucket) -> Self {
        Self {
            first,
            second: Some(second),
        }
    }

    fn buckets(self) -> impl Iterator<Item = Bucket> {
        std::iter::once(self.first).chain(self.second)
    }

    fn kept(self, keep: impl Fn(Bucket) -> bool) -> Option<Self> {
        let mut kept = self.buckets().filter(|bucket| keep(*bucket));
        let first = kept.next()?;
        Some(Self {
            first,
            second: kept.next(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Priority {
    Critical,
    Background,
    Spare,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Stand {
    #[default]
    Open,
    Draining,
    Halted,
}

impl Stand {
    pub(crate) const fn serves(self, bucket: Bucket, priority: Priority) -> bool {
        match self {
            Self::Open => true,
            Self::Draining => {
                matches!(priority, Priority::Critical)
                    && matches!(bucket, Bucket::Order | Bucket::Quote)
            }
            Self::Halted => false,
        }
    }
}

struct Ticket {
    choice: Choice,
    priority: Priority,
    reply: oneshot::Sender<Bucket>,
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
    stand: Arc<watch::Sender<Stand>>,
}

impl std::fmt::Debug for Ticket {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Ticket")
            .field("choice", &self.choice)
            .field("priority", &self.priority)
            .finish_non_exhaustive()
    }
}

impl Pacer {
    pub(crate) fn new(ceilings: Ceilings) -> (Self, Scheduler) {
        let (tickets, queue) = mpsc::channel(TICKET_CAPACITY);
        let (stand, standing) = watch::channel(Stand::Open);
        (
            Self {
                tickets,
                ceilings,
                stand: Arc::new(stand),
            },
            Scheduler {
                ceilings,
                queue,
                standing,
            },
        )
    }

    pub(crate) fn stand(&self, stand: Stand) {
        self.stand.send_replace(stand);
    }

    pub(crate) async fn permit(&self, bucket: Bucket, priority: Priority) -> bool {
        self.permit_any(Choice::of(bucket), priority)
            .await
            .is_some()
    }

    pub(crate) async fn permit_any(&self, choice: Choice, priority: Priority) -> Option<Bucket> {
        let choice = if priority == Priority::Background {
            choice.kept(|bucket| !self.ceilings.reserves_none(bucket))?
        } else {
            choice
        };
        let (reply, answer) = oneshot::channel();
        self.tickets
            .send(Message::Asked(Ticket {
                choice,
                priority,
                reply,
            }))
            .await
            .ok()?;
        answer.await.ok()
    }

    pub(crate) async fn permit_within(
        &self,
        bucket: Bucket,
        priority: Priority,
        within: Duration,
    ) -> bool {
        self.permit_any_within(Choice::of(bucket), priority, within)
            .await
            .is_some()
    }

    pub(crate) async fn permit_any_within(
        &self,
        choice: Choice,
        priority: Priority,
        within: Duration,
    ) -> Option<Bucket> {
        tokio::time::timeout(within, self.permit_any(choice, priority))
            .await
            .ok()
            .flatten()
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
    standing: watch::Receiver<Stand>,
}

pub(crate) async fn run(scheduler: Scheduler) {
    let Scheduler {
        ceilings,
        mut queue,
        mut standing,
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
        waiting.retain(|ticket| !ticket.reply.is_closed());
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
        let stand = *standing.borrow_and_update();

        if let Some((at, bucket)) = servable(&waiting, &meters, now, stand) {
            let ticket = waiting.remove(at);
            if ticket.reply.send(bucket).is_err() {
                continue;
            }
            super::usage::note_grant(bucket);
            if let Some((_, meter)) = meters.iter_mut().find(|(held, _)| *held == bucket) {
                meter.grant(now, ticket.priority);
            }
            continue;
        }

        let Some(until) = soonest(&waiting, &meters, now, stand) else {
            if open {
                tokio::select! {
                    biased;
                    arrived = queue.recv() => match arrived {
                        Some(next) => absorb(next, &mut waiting, &mut meters),
                        None => open = false,
                    },
                    changed = standing.changed() => open = changed.is_ok() && open,
                }
            } else if standing.changed().await.is_err() {
                return;
            }
            continue;
        };
        if open {
            tokio::select! {
                biased;
                arrived = queue.recv() => match arrived {
                    Some(next) => absorb(next, &mut waiting, &mut meters),
                    None => open = false,
                },
                _ = standing.changed() => {}
                () = sleep_until(until) => {}
            }
        } else {
            sleep_until(until).await;
        }
    }
}

fn meter_of(meters: &[(Bucket, Meter)], bucket: Bucket) -> Option<&Meter> {
    meters
        .iter()
        .find(|(held, _)| *held == bucket)
        .map(|(_, meter)| meter)
}

fn freest(
    ticket: &Ticket,
    meters: &[(Bucket, Meter)],
    now: Instant,
    stand: Stand,
) -> Option<Bucket> {
    ticket
        .choice
        .buckets()
        .filter(|bucket| stand.serves(*bucket, ticket.priority))
        .filter_map(|bucket| match meter_of(meters, bucket) {
            None => Some((bucket, None)),
            Some(meter) => meter
                .ready_at(now, ticket.priority)
                .is_none()
                .then(|| (bucket, meter.last_grant())),
        })
        .min_by_key(|(_, last)| *last)
        .map(|(bucket, _)| bucket)
}

fn servable(
    waiting: &[Ticket],
    meters: &[(Bucket, Meter)],
    now: Instant,
    stand: Stand,
) -> Option<(usize, Bucket)> {
    [Priority::Critical, Priority::Background, Priority::Spare]
        .into_iter()
        .find_map(|priority| {
            waiting
                .iter()
                .enumerate()
                .filter(|(_, ticket)| ticket.priority == priority)
                .find_map(|(at, ticket)| {
                    freest(ticket, meters, now, stand).map(|bucket| (at, bucket))
                })
        })
}

fn soonest(
    waiting: &[Ticket],
    meters: &[(Bucket, Meter)],
    now: Instant,
    stand: Stand,
) -> Option<Instant> {
    waiting
        .iter()
        .filter_map(|ticket| {
            ticket
                .choice
                .buckets()
                .filter(|bucket| stand.serves(*bucket, ticket.priority))
                .filter_map(|bucket| {
                    meter_of(meters, bucket).and_then(|meter| meter.ready_at(now, ticket.priority))
                })
                .min()
        })
        .min()
        .map(|at| at.max(now + Duration::from_millis(1)))
}

#[cfg(test)]
#[path = "../../tests/dhan/pacing.rs"]
mod tests;
