use std::sync::Arc;

use crate::market_data::snapshot::{EvaluationSnapshot, StrikeSlot, UnderlyingQuote};
use crate::market_data::spots::Spots;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScanBand {
    One,
    Two,
    Three,
}

impl ScanBand {
    pub(crate) const fn per_side(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::One => "±1",
            Self::Two => "±2",
            Self::Three => "±3",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ScanWindow {
    pub(crate) underlying: usize,
    pub(crate) centre_units: i64,
    pub(crate) ladder: (usize, usize),
    pub(crate) strikes: Vec<StrikeSlot>,
    pub(crate) pairs: Vec<(usize, usize)>,
    pub(crate) complete: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SelectorStats {
    pub(crate) eligible_underlyings: usize,
    pub(crate) incomplete_windows: usize,
    pub(crate) unpriced_underlyings: usize,
    pub(crate) pairs: usize,
    pub(crate) eligible_strikes: usize,
    pub(crate) excluded_strikes: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct ScanPlan {
    pub(crate) universe_version: u64,
    pub(crate) generation: u32,
    pub(crate) underlyings: usize,
    pub(crate) windows: Vec<ScanWindow>,
    pub(crate) stats: SelectorStats,
}

pub(crate) const RECENTRE_NUMERATOR: i64 = 65;
pub(crate) const RECENTRE_DENOMINATOR: i64 = 100;

pub(crate) fn drifted_past_hysteresis(
    spot_units: i64,
    centre_units: i64,
    strike_step_units: i64,
) -> bool {
    if strike_step_units <= 0 {
        return false;
    }
    let distance = spot_units.saturating_sub(centre_units).saturating_abs();
    distance.saturating_mul(RECENTRE_DENOMINATOR)
        > strike_step_units.saturating_mul(RECENTRE_NUMERATOR)
}

pub(crate) fn atm_index(strikes: &[StrikeSlot], spot_units: i64) -> Option<usize> {
    let mut best: Option<(usize, i64)> = None;
    for (at, slot) in strikes.iter().enumerate() {
        let distance = slot
            .strike_units
            .saturating_sub(spot_units)
            .saturating_abs();
        match best {
            Some((_, closest)) if distance >= closest => {}
            _ => best = Some((at, distance)),
        }
    }
    best.map(|(at, _)| at)
}

fn window_bounds(strikes: usize, centre: usize, per_side: usize) -> (usize, usize) {
    let first = centre.saturating_sub(per_side);
    let last = centre
        .saturating_add(per_side)
        .min(strikes.saturating_sub(1));
    (first, last)
}

pub(crate) fn plan(snapshot: &EvaluationSnapshot, spots: &Spots, band: ScanBand) -> ScanPlan {
    let per_side = band.per_side();
    let required = per_side * 2 + 1;
    let mut windows = Vec::with_capacity(snapshot.underlyings.len());
    let mut stats = SelectorStats::default();

    for (at, underlying) in snapshot.underlyings.iter().enumerate() {
        let Some(spot_units) = spots.price_of(underlying.spot) else {
            stats.unpriced_underlyings += 1;
            continue;
        };
        let Some(window) = build_window(
            snapshot,
            underlying,
            (at, spot_units),
            per_side,
            required,
            &mut stats,
        ) else {
            continue;
        };
        stats.pairs += window.pairs.len();
        if !window.complete {
            stats.incomplete_windows += 1;
        }
        if !window.pairs.is_empty() {
            stats.eligible_underlyings += 1;
        }
        windows.push(window);
    }

    ScanPlan {
        universe_version: snapshot.universe_version,
        generation: snapshot.generation,
        underlyings: snapshot.underlyings.len(),
        windows,
        stats,
    }
}

fn build_window(
    snapshot: &EvaluationSnapshot,
    underlying: &UnderlyingQuote,
    (at, spot_units): (usize, i64),
    per_side: usize,
    required: usize,
    stats: &mut SelectorStats,
) -> Option<ScanWindow> {
    let centre = atm_index(&underlying.strikes, spot_units)?;
    let (first, last) = window_bounds(underlying.strikes.len(), centre, per_side);

    let mut strikes = Vec::with_capacity(required);
    for slot in &underlying.strikes[first..=last] {
        if eligible(snapshot, *slot) {
            stats.eligible_strikes += 1;
            strikes.push(*slot);
        } else {
            stats.excluded_strikes += 1;
        }
    }

    let mut pairs = Vec::new();
    for lower in 0..strikes.len() {
        for upper in lower + 1..strikes.len() {
            pairs.push((lower, upper));
        }
    }

    Some(ScanWindow {
        underlying: at,
        centre_units: underlying.strikes.get(centre)?.strike_units,
        ladder: (first, last),
        complete: last - first + 1 == required && strikes.len() == required,
        strikes,
        pairs,
    })
}

fn eligible(snapshot: &EvaluationSnapshot, slot: StrikeSlot) -> bool {
    [slot.call, slot.put].into_iter().all(|index| {
        snapshot
            .contract(index)
            .is_some_and(|quote| quote.book_live && quote.has_two_sided_touch())
    })
}

fn eligibility_changed(snapshot: &EvaluationSnapshot, window: &ScanWindow) -> bool {
    let Some(underlying) = snapshot.underlyings.get(window.underlying) else {
        return true;
    };
    let (first, last) = window.ladder;
    let Some(ladder) = underlying.strikes.get(first..=last) else {
        return true;
    };
    let mut kept = window.strikes.iter();
    for slot in ladder {
        if eligible(snapshot, *slot) && kept.next() != Some(slot) {
            return true;
        }
    }
    kept.next().is_some()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Rebuild {
    Fresh,
    Recentre,
    Eligibility,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SelectorSummary {
    pub(crate) band: &'static str,
    pub(crate) rebuilds: u64,
    pub(crate) recentres: u64,
    pub(crate) stats: SelectorStats,
}

#[derive(Debug)]
pub(crate) struct Selector {
    band: Option<ScanBand>,
    plan: Option<Arc<ScanPlan>>,
    recentres: u64,
    rebuilds: u64,
}

impl Selector {
    pub(crate) const fn new(band: Option<ScanBand>) -> Self {
        Self {
            band,
            plan: None,
            recentres: 0,
            rebuilds: 0,
        }
    }

    pub(crate) fn reconcile(&mut self, snapshot: &EvaluationSnapshot, spots: &Spots) -> bool {
        let Some(band) = self.band else {
            return false;
        };
        let Some(reason) = self.rebuild_reason(snapshot, spots) else {
            return false;
        };
        if reason == Rebuild::Recentre {
            self.recentres += 1;
        }
        self.rebuilds += 1;
        self.plan = Some(Arc::new(plan(snapshot, spots, band)));
        true
    }

    fn rebuild_reason(&self, snapshot: &EvaluationSnapshot, spots: &Spots) -> Option<Rebuild> {
        let Some(current) = &self.plan else {
            return Some(Rebuild::Fresh);
        };
        if current.generation != snapshot.generation
            || current.universe_version != snapshot.universe_version
            || current.windows.len() != snapshot.underlyings.len()
        {
            return Some(Rebuild::Fresh);
        }
        let drifted = current.windows.iter().any(|window| {
            snapshot
                .underlyings
                .get(window.underlying)
                .and_then(|underlying| {
                    let spot = spots.price_of(underlying.spot)?;
                    Some(drifted_past_hysteresis(
                        spot,
                        window.centre_units,
                        underlying.strike_step_units,
                    ))
                })
                .unwrap_or(false)
        });
        if drifted {
            return Some(Rebuild::Recentre);
        }
        current
            .windows
            .iter()
            .any(|window| eligibility_changed(snapshot, window))
            .then_some(Rebuild::Eligibility)
    }

    pub(crate) fn plan(&self) -> Option<&ScanPlan> {
        self.plan.as_deref()
    }

    pub(crate) fn shared_plan(&self) -> Option<Arc<ScanPlan>> {
        self.plan.clone()
    }

    pub(crate) fn band_label(&self) -> &'static str {
        self.band.map_or("unconfigured", ScanBand::label)
    }

    pub(crate) fn summary(&self) -> SelectorSummary {
        SelectorSummary {
            band: self.band_label(),
            rebuilds: self.rebuilds,
            recentres: self.recentres,
            stats: self
                .plan
                .as_ref()
                .map(|plan| plan.stats)
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/selector.rs"]
mod tests;
