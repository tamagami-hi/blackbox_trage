use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::Instant;

use super::agreement::Compare;
use super::batch::{Gathered, priced, unquoted};
use super::exact::{Measure, Note, Quote};
use super::twenty::skips_quote;
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::dhan::feed_packets::Depth;
use crate::market_data::spots::{Carrier, SpotDesk};
use crate::metrics::limits::{QUOTE_GUARD_MILLIS, QUOTES_PER_SECOND};

pub(crate) const POLL_EVERY: Duration =
    Duration::from_millis(1_000 / QUOTES_PER_SECOND + QUOTE_GUARD_MILLIS);

pub(crate) type Legs = [i32; BOX_LEGS];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QuotedLeg {
    pub(crate) depth: Depth,
    pub(crate) at_ms: i64,
}

pub(crate) type QuotedLegs = BTreeMap<i32, QuotedLeg>;

pub(crate) trait Track {
    fn riders(&self) -> Vec<Legs> {
        Vec::new()
    }

    fn tracked(&self, _read: &BTreeMap<i32, Depth>, _at_ms: i64) {}
}

pub(crate) fn merged(
    previous: &QuotedLegs,
    read: &BTreeMap<i32, Depth>,
    at_ms: i64,
    riding: &BTreeSet<i32>,
) -> QuotedLegs {
    let mut kept: QuotedLegs = previous
        .iter()
        .filter(|(id, _)| riding.contains(id))
        .map(|(id, leg)| (*id, *leg))
        .collect();
    for (id, depth) in read {
        if riding.contains(id) {
            kept.insert(
                *id,
                QuotedLeg {
                    depth: *depth,
                    at_ms,
                },
            );
        }
    }
    kept
}

fn gather_unquoted(
    first: Ticketed,
    inbound: &mut mpsc::Receiver<Ticketed>,
) -> (Vec<Ticketed>, Option<Ticketed>) {
    let mut batch = vec![first];
    while let Ok(next) = inbound.try_recv() {
        if !skips_quote(&next.command) {
            return (batch, Some(next));
        }
        batch.push(next);
    }
    (batch, None)
}

fn gather(
    first: Option<Ticketed>,
    inbound: &mut mpsc::Receiver<Ticketed>,
    spots: usize,
    riders: &[Legs],
) -> (Gathered, Option<Ticketed>) {
    let mut gathered = Gathered::keeping_room_for(spots);
    let mut carried = None;
    if let Some(first) = first {
        gathered.take(first);
        while let Ok(next) = inbound.try_recv() {
            if skips_quote(&next.command) || !gathered.room_for(&next.command) {
                carried = Some(next);
                break;
            }
            gathered.take(next);
        }
    }
    for legs in riders {
        if gathered.room_for_legs(*legs) {
            gathered.ride(*legs);
        }
    }
    (gathered, carried)
}

pub(crate) async fn forward(
    mut inbound: mpsc::Receiver<Ticketed>,
    outbound: mpsc::Sender<Ticketed>,
    stage: &(impl Measure + Quote + Compare + Track),
    desk: &SpotDesk,
    report: impl Fn(Note),
) {
    let mut carried: Option<Ticketed> = None;
    let mut due = Instant::now() + POLL_EVERY;
    loop {
        let mut first = match carried.take() {
            Some(queued) => Some(queued),
            None => tokio::select! {
                received = inbound.recv() => match received {
                    Some(queued) => Some(queued),
                    None => return,
                },
                () = tokio::time::sleep_until(due) => None,
            },
        };
        if let Some(queued) = first.take_if(|queued| skips_quote(&queued.command)) {
            let (batch, over) = gather_unquoted(queued, &mut inbound);
            carried = over;
            for queued in unquoted(batch, stage, &report).await {
                if outbound.send(queued).await.is_err() {
                    return;
                }
            }
            continue;
        }
        let riders = stage.riders();
        if first.is_none() && riders.is_empty() {
            due = Instant::now() + POLL_EVERY;
            continue;
        }
        let (gathered, over) = gather(
            first,
            &mut inbound,
            desk.due(Instant::now(), Carrier::Quote),
            &riders,
        );
        carried = over;
        for queued in priced(gathered, stage, desk, &report).await {
            if outbound.send(queued).await.is_err() {
                return;
            }
        }
        due = Instant::now() + POLL_EVERY;
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/poll.rs"]
mod tests;
