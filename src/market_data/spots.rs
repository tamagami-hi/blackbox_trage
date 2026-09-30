use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use crate::dhan::instruments::master::security_id_of;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::subscription::Subscription;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct SpotKey {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
}

impl SpotKey {
    pub(crate) fn of(instrument: &Subscription) -> Option<Self> {
        security_id_of(&instrument.security_id).map(|security_id| Self {
            segment: instrument.segment,
            security_id,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SpotPrice {
    pub(crate) units: i64,
    pub(crate) arrived: Instant,
    pub(crate) arrived_ms: i64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Spots {
    prices: BTreeMap<SpotKey, SpotPrice>,
    tracked: usize,
}

impl Spots {
    pub(crate) fn from_prices(
        prices: impl IntoIterator<Item = (SpotKey, i64)>,
        arrived: Instant,
        arrived_ms: i64,
    ) -> Self {
        let prices: BTreeMap<SpotKey, SpotPrice> = prices
            .into_iter()
            .map(|(key, units)| {
                (
                    key,
                    SpotPrice {
                        units,
                        arrived,
                        arrived_ms,
                    },
                )
            })
            .collect();
        Self {
            tracked: prices.len(),
            prices,
        }
    }

    pub(crate) fn price_of(&self, key: SpotKey) -> Option<i64> {
        self.prices.get(&key).map(|price| price.units)
    }

    pub(crate) fn oldest_ms(&self) -> Option<i64> {
        self.prices.values().map(|price| price.arrived_ms).min()
    }

    pub(crate) fn priced(&self) -> usize {
        self.prices.len()
    }

    pub(crate) const fn tracked(&self) -> usize {
        self.tracked
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Carrier {
    Quote,
    Selector,
}

#[derive(Debug, Default)]
struct Carriage {
    instruments: Vec<Subscription>,
    interval: Option<Duration>,
    carried_at: Option<Instant>,
    carrying: bool,
    riding_stopped: bool,
}

impl Carriage {
    fn due(&self, now: Instant, carrier: Carrier) -> bool {
        let Some(interval) = self.interval else {
            return false;
        };
        (carrier == Carrier::Selector || !self.riding_stopped)
            && !self.carrying
            && !self.instruments.is_empty()
            && self
                .carried_at
                .is_none_or(|at| now.saturating_duration_since(at) >= interval)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SpotDesk {
    published: Arc<watch::Sender<Arc<Spots>>>,
    carriage: Arc<Mutex<Carriage>>,
}

impl Default for SpotDesk {
    fn default() -> Self {
        Self {
            published: Arc::new(watch::Sender::new(Arc::new(Spots::default()))),
            carriage: Arc::new(Mutex::new(Carriage::default())),
        }
    }
}

impl SpotDesk {
    fn carriage(&self) -> std::sync::MutexGuard<'_, Carriage> {
        self.carriage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<Arc<Spots>> {
        self.published.subscribe()
    }

    pub(crate) fn latest(&self) -> Arc<Spots> {
        Arc::clone(&self.published.borrow())
    }

    pub(crate) fn carry(&self, instruments: Vec<Subscription>) {
        let tracked = instruments.len();
        {
            let mut carriage = self.carriage();
            carriage.instruments = instruments;
            carriage.carried_at = None;
            carriage.carrying = false;
        }
        self.published.send_replace(Arc::new(Spots {
            prices: BTreeMap::new(),
            tracked,
        }));
    }

    pub(crate) fn every(&self, interval: Duration) {
        self.carriage().interval = Some(interval);
    }

    pub(crate) fn due(&self, now: Instant, carrier: Carrier) -> usize {
        let carriage = self.carriage();
        if carriage.due(now, carrier) {
            carriage.instruments.len()
        } else {
            0
        }
    }

    pub(crate) fn claim(
        &self,
        now: Instant,
        room: usize,
        carrier: Carrier,
    ) -> Option<Vec<Subscription>> {
        let mut carriage = self.carriage();
        if !carriage.due(now, carrier) || carriage.instruments.len() > room {
            return None;
        }
        carriage.carrying = true;
        Some(carriage.instruments.clone())
    }

    pub(crate) fn absorb(&self, units: &BTreeMap<Subscription, i64>, now: Instant, now_ms: i64) {
        {
            let mut carriage = self.carriage();
            carriage.carrying = false;
            carriage.carried_at = Some(now);
        }
        self.published.send_modify(|spots| {
            let mut next = Spots::clone(spots);
            for (instrument, price) in units {
                if let Some(key) = SpotKey::of(instrument) {
                    next.prices.insert(
                        key,
                        SpotPrice {
                            units: *price,
                            arrived: now,
                            arrived_ms: now_ms,
                        },
                    );
                }
            }
            *spots = Arc::new(next);
        });
    }

    pub(crate) fn release(&self) {
        self.carriage().carrying = false;
    }

    pub(crate) fn stop_riding(&self) -> bool {
        let mut carriage = self.carriage();
        carriage.carrying = false;
        !std::mem::replace(&mut carriage.riding_stopped, true)
    }

    pub(crate) fn restore_riding(&self) {
        self.carriage().riding_stopped = false;
    }
}

#[cfg(test)]
#[path = "../../tests/market_data/spots.rs"]
mod tests;
