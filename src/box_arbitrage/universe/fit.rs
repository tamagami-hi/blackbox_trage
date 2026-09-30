use std::collections::BTreeMap;

use super::Catalog;
use super::band::{FALLBACK_EVIDENCE, FALLBACK_STRIKES_PER_SIDE, STRIKES_PER_SIDE};
use crate::dhan::instruments::master::UnderlyingKey;
use crate::dhan::instruments::subscription::{MAX_PER_CONNECTION, MAX_PER_MESSAGE};
use crate::market_data::MarketState;
use crate::market_data::coverage::UniverseReport;
use crate::telegram::{Notice, Topic};

pub(crate) enum Planned {
    Fits(Box<MarketState>, UniverseReport),
    Narrowed {
        market: Box<MarketState>,
        report: UniverseReport,
        wide: usize,
    },
    Over {
        wide: usize,
        narrow: usize,
    },
}

pub(crate) fn plan_band(catalog: &Catalog, spot_units: &BTreeMap<UnderlyingKey, i64>) -> Planned {
    let at = |per_side| {
        MarketState::build(
            &catalog.ladders,
            &catalog.spots,
            spot_units,
            per_side,
            &catalog.held,
        )
    };
    let (market, report) = at(STRIKES_PER_SIDE);
    let wide = market.contracts();
    if wide <= MAX_PER_CONNECTION {
        return Planned::Fits(Box::new(market), report);
    }
    let (market, report) = at(FALLBACK_STRIKES_PER_SIDE);
    let narrow = market.contracts();
    if narrow <= MAX_PER_CONNECTION {
        Planned::Narrowed {
            market: Box::new(market),
            report,
            wide,
        }
    } else {
        Planned::Over { wide, narrow }
    }
}

pub(crate) fn narrowed_detail(wide: usize, narrow: usize) -> String {
    format!(
        "at ATM ±{STRIKES_PER_SIDE} the universe is {wide} instruments, {} over the \
         {MAX_PER_CONNECTION} one connection holds, so today's band is ATM \
         ±{FALLBACK_STRIKES_PER_SIDE}: {narrow} instruments ({FALLBACK_EVIDENCE})",
        wide.saturating_sub(MAX_PER_CONNECTION)
    )
}

pub(crate) fn over_detail(wide: usize, narrow: usize) -> String {
    format!(
        "at ATM ±{FALLBACK_STRIKES_PER_SIDE} the universe is still {narrow} instruments, {} over \
         the {MAX_PER_CONNECTION} one connection holds (±{STRIKES_PER_SIDE} was {wide}), so \
         nothing is subscribed today ({FALLBACK_EVIDENCE})",
        narrow.saturating_sub(MAX_PER_CONNECTION)
    )
}

pub(crate) struct Built<'report> {
    pub(crate) report: &'report UniverseReport,
    pub(crate) per_side: usize,
    pub(crate) instruments: usize,
    pub(crate) spots_priced: usize,
    pub(crate) spots_asked: usize,
    pub(crate) wide: Option<usize>,
}

pub(crate) fn built_notice(built: &Built<'_>) -> Notice {
    let notice = match built.wide {
        None => Notice::info(Topic::Universe, "the trading universe is built"),
        Some(wide) => Notice::problem(
            Topic::Universe,
            format!(
                "the trading universe is built at ATM ±{}, because ATM ±{STRIKES_PER_SIDE} does \
                 not fit one feed connection today",
                built.per_side
            ),
        )
        .fact(
            "decided band",
            format!(
                "ATM ±{STRIKES_PER_SIDE}, {wide} instruments, {} over the {MAX_PER_CONNECTION} \
                 per connection",
                wide.saturating_sub(MAX_PER_CONNECTION)
            ),
        ),
    }
    .fact("band", format!("ATM ±{}", built.per_side))
    .fact(
        "spots priced",
        format!("{} of {}", built.spots_priced, built.spots_asked),
    )
    .fact("option legs", built.report.legs)
    .fact(
        "chains",
        format!("{} of {}", built.report.priced, built.report.chains),
    )
    .fact(
        "subscription",
        format!(
            "{} instruments in {} messages",
            built.instruments,
            built.instruments.div_ceil(MAX_PER_MESSAGE)
        ),
    );
    match built.wide {
        Some(_) => notice.next(format!(
            "every chain trades today on the narrower band; tomorrow's universe is planned at ATM \
             ±{STRIKES_PER_SIDE} again ({FALLBACK_EVIDENCE})"
        )),
        None => notice,
    }
}

pub(crate) fn over_notice(wide: usize, narrow: usize) -> Notice {
    Notice::problem(
        Topic::Universe,
        format!(
            "the universe does not fit one feed connection even at ATM \
             ±{FALLBACK_STRIKES_PER_SIDE}, so nothing is subscribed today"
        ),
    )
    .fact(
        "decided band",
        format!("ATM ±{STRIKES_PER_SIDE}, {wide} instruments"),
    )
    .fact(
        "fallback band",
        format!("ATM ±{FALLBACK_STRIKES_PER_SIDE}, {narrow} instruments"),
    )
    .fact("per connection", MAX_PER_CONNECTION)
    .error(over_detail(wide, narrow))
    .next(
        "the engine does not build the band again today; fitting a universe this large needs \
         fewer strikes per side or fewer underlyings, which is the operator's decision (FEED-17)",
    )
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/universe/fit.rs"]
mod tests;
