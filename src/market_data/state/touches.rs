use std::collections::BTreeMap;
use std::time::Instant;

const TRAIL: usize = 16;
pub(crate) const BID: usize = 0;
pub(crate) const ASK: usize = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Feed {
    Depth,
    Main,
}

#[derive(Clone, Copy, Debug, Default)]
struct Touch {
    price: i64,
    at_us: u64,
    matched: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Trail {
    touches: [Touch; TRAIL],
    len: usize,
    next: usize,
    last: Option<i64>,
}

impl Trail {
    fn started(last: Option<i64>) -> Self {
        Self {
            last,
            ..Self::default()
        }
    }

    fn matchable(&self, price: i64) -> Option<usize> {
        for back in 1..=self.len {
            let at = (self.next + TRAIL - back) % TRAIL;
            let touch = self.touches[at];
            if touch.matched {
                return None;
            }
            if touch.price == price {
                return Some(at);
            }
        }
        None
    }

    fn push(&mut self, touch: Touch) -> Option<Touch> {
        let evicted = (self.len == TRAIL).then(|| self.touches[self.next]);
        self.touches[self.next] = touch;
        self.next = (self.next + 1) % TRAIL;
        self.len = (self.len + 1).min(TRAIL);
        evicted
    }
}

#[derive(Clone, Copy, Debug)]
struct Pair {
    depth: [Trail; 2],
    main: [Trail; 2],
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TouchTally {
    pub(crate) depth_updates: u64,
    pub(crate) main_updates: u64,
    pub(crate) depth_touches: u64,
    pub(crate) main_touches: u64,
    pub(crate) matched: u64,
    pub(crate) missed_by_depth: u64,
    pub(crate) missed_by_main: u64,
    pub(crate) leads_us: Vec<i64>,
}

impl TouchTally {
    fn clear(&mut self) {
        for count in [
            &mut self.depth_updates,
            &mut self.main_updates,
            &mut self.depth_touches,
            &mut self.main_touches,
            &mut self.matched,
            &mut self.missed_by_depth,
            &mut self.missed_by_main,
        ] {
            *count = 0;
        }
        self.leads_us.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Touches {
    compared: Vec<bool>,
    pairs: BTreeMap<usize, Pair>,
    origin: Option<Instant>,
    tally: TouchTally,
}

pub(crate) type Sides = [Option<i64>; 2];

impl Touches {
    pub(crate) fn sized(contracts: usize) -> Self {
        Self {
            compared: vec![false; contracts],
            ..Self::default()
        }
    }

    pub(crate) fn timed_from(&mut self, origin: Instant) {
        self.origin = Some(origin);
    }

    pub(crate) fn compared(&self, flat: usize) -> bool {
        self.compared.get(flat).copied().unwrap_or(false)
    }

    pub(crate) fn count(&self) -> usize {
        self.pairs.len()
    }

    pub(crate) fn begin(&mut self, flat: usize, main: Sides, depth: Sides) {
        if self.origin.is_none() {
            return;
        }
        let Some(compared) = self.compared.get_mut(flat) else {
            return;
        };
        *compared = true;
        self.pairs.insert(
            flat,
            Pair {
                depth: depth.map(Trail::started),
                main: main.map(Trail::started),
            },
        );
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(usize) -> bool) {
        let ended: Vec<usize> = self
            .pairs
            .keys()
            .copied()
            .filter(|flat| !keep(*flat))
            .collect();
        for flat in ended {
            if let Some(compared) = self.compared.get_mut(flat) {
                *compared = false;
            }
            self.pairs.remove(&flat);
        }
    }

    pub(crate) fn main_book(&mut self, flat: usize, touch: Sides, at_us: u64) {
        self.tally.main_updates += 1;
        for side in [BID, ASK] {
            self.changed(flat, Feed::Main, side, touch[side], at_us);
        }
    }

    pub(crate) fn depth_side(&mut self, flat: usize, side: usize, price: Option<i64>, at: Instant) {
        let Some(origin) = self.origin else {
            return;
        };
        self.tally.depth_updates += 1;
        let at_us = at.saturating_duration_since(origin).as_micros() as u64;
        self.changed(flat, Feed::Depth, side, price, at_us);
    }

    pub(crate) fn drain(&mut self, record: impl FnOnce(&TouchTally)) {
        if self.tally.depth_updates == 0 && self.tally.main_updates == 0 {
            return;
        }
        record(&self.tally);
        self.tally.clear();
    }

    fn changed(&mut self, flat: usize, feed: Feed, side: usize, price: Option<i64>, at_us: u64) {
        let (Some(pair), Some(price)) = (self.pairs.get_mut(&flat), price) else {
            return;
        };
        let (own, other) = match feed {
            Feed::Depth => (&mut pair.depth[side], &mut pair.main[side]),
            Feed::Main => (&mut pair.main[side], &mut pair.depth[side]),
        };
        if own.last == Some(price) {
            return;
        }
        own.last = Some(price);
        let tally = &mut self.tally;
        match feed {
            Feed::Depth => tally.depth_touches += 1,
            Feed::Main => tally.main_touches += 1,
        }
        let matched = other.matchable(price);
        if let Some(at) = matched {
            other.touches[at].matched = true;
            let shown_us = other.touches[at].at_us as i64;
            tally.leads_us.push(match feed {
                Feed::Main => at_us as i64 - shown_us,
                Feed::Depth => shown_us - at_us as i64,
            });
            tally.matched += 1;
        }
        let evicted = own.push(Touch {
            price,
            at_us,
            matched: matched.is_some(),
        });
        if evicted.is_some_and(|touch| !touch.matched) {
            match feed {
                Feed::Depth => tally.missed_by_main += 1,
                Feed::Main => tally.missed_by_depth += 1,
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/market_data/state_touches.rs"]
mod tests;
