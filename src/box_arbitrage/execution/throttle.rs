use std::collections::VecDeque;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use std::collections::BTreeSet;

use super::records::{Event, Mode, Record};
use crate::metrics::limits::{
    ORDERS_PER_DAY, ORDERS_PER_HOUR, ORDERS_PER_MINUTE, ORDERS_PER_SECOND,
};

const SECOND: Duration = Duration::from_secs(1);
const WINDOWS: [(Duration, u64); 3] = [
    (SECOND, ORDERS_PER_SECOND),
    (Duration::from_secs(60), ORDERS_PER_MINUTE),
    (Duration::from_secs(3_600), ORDERS_PER_HOUR),
];

#[derive(Clone, Debug, Default)]
pub(crate) struct OrderMeter {
    sent: VecDeque<Instant>,
    today: u64,
    busiest_second: u64,
    held_until: Option<Instant>,
}

impl OrderMeter {
    pub(crate) fn resumed(records: &[Record], day_began_ms: i64) -> Self {
        let live: BTreeSet<&str> = records
            .iter()
            .filter_map(|record| match &record.event {
                Event::EntryIntent(entry) if entry.mode == Mode::Live => {
                    Some(entry.intent.as_str())
                }
                _ => None,
            })
            .collect();
        let today = records
            .iter()
            .filter(|record| record.at_ms >= day_began_ms)
            .filter(|record| {
                matches!(&record.event, Event::Dispatched(sent) if live.contains(sent.intent.as_str()))
            })
            .count() as u64;
        Self {
            today,
            ..Self::default()
        }
    }

    fn forget(&mut self, now: Instant) {
        let horizon = WINDOWS[WINDOWS.len() - 1].0;
        while self
            .sent
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= horizon)
        {
            self.sent.pop_front();
        }
    }

    fn inside(&self, now: Instant, span: Duration) -> impl Iterator<Item = &Instant> {
        self.sent
            .iter()
            .filter(move |at| now.saturating_duration_since(**at) < span)
    }

    pub(crate) fn wait(&mut self, now: Instant) -> Duration {
        self.forget(now);
        let held = self
            .held_until
            .map_or(Duration::ZERO, |until| until.saturating_duration_since(now));
        WINDOWS
            .iter()
            .filter_map(|(span, cap)| {
                let inside: Vec<&Instant> = self.inside(now, *span).collect();
                let over = (inside.len() as u64).checked_sub(*cap)?;
                let releasing = inside.get(over as usize)?;
                Some(span.saturating_sub(now.saturating_duration_since(**releasing)))
            })
            .max()
            .unwrap_or(Duration::ZERO)
            .max(held)
    }

    pub(crate) fn room(&self, now: Instant) -> u64 {
        WINDOWS
            .iter()
            .filter(|(span, _)| *span > SECOND)
            .map(|(span, cap)| cap.saturating_sub(self.inside(now, *span).count() as u64))
            .fold(self.room_today(), u64::min)
    }

    pub(crate) fn throttled(&mut self, now: Instant) {
        let until = now + SECOND;
        self.held_until = Some(self.held_until.map_or(until, |held| held.max(until)));
    }

    pub(crate) const fn room_today(&self) -> u64 {
        ORDERS_PER_DAY.saturating_sub(self.today)
    }

    pub(crate) fn take(&mut self, now: Instant) -> Result<()> {
        if self.room_today() == 0 {
            bail!("the {ORDERS_PER_DAY} orders a day are spent");
        }
        let wait = self.wait(now);
        if !wait.is_zero() {
            bail!("an order was sent {wait:?} before its rate window allowed it");
        }
        self.sent.push_back(now);
        self.today += 1;
        let this_second = self.inside(now, SECOND).count() as u64;
        self.busiest_second = self.busiest_second.max(this_second);
        Ok(())
    }

    pub(crate) async fn pace(&mut self) -> Result<()> {
        loop {
            let wait = self.wait(Instant::now());
            if wait.is_zero() {
                return self.take(Instant::now());
            }
            tokio::time::sleep(wait).await;
        }
    }

    #[cfg(test)]
    pub(crate) fn with_recent(sent: usize, at: Instant) -> Self {
        Self {
            sent: std::iter::repeat_n(at, sent).collect(),
            today: sent as u64,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn with_room(room: u64) -> Self {
        Self {
            today: ORDERS_PER_DAY - room,
            ..Self::default()
        }
    }

    pub(crate) const fn today(&self) -> u64 {
        self.today
    }

    pub(crate) const fn busiest_second(&self) -> u64 {
        self.busiest_second
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/throttle.rs"]
mod tests;
