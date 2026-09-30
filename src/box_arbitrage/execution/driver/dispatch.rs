use std::time::{Duration, Instant};

use anyhow::Result;

use super::super::book::Book;
use super::super::journal::Journal;
use super::super::paper::Liquidity;
use super::super::plan::dispatch_order;
use super::super::records::{
    Acknowledged, BoxPhase, Cancelled, Dispatched, Event, Fill, LegIntent, correlation, fill_id,
};
use super::super::retry::Ending;
use super::super::venue::Placer;
use super::{Session, commit};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::control::profiles::{OrderType, ProductKind, Validity};
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::request::Kind;
use crate::metrics::latency::LegStage;

pub(super) struct Working {
    pub(super) intent: String,
    pub(super) phase: BoxPhase,
    pub(super) attempt: u32,
    pub(super) legs: [LegIntent; BOX_LEGS],
    pub(super) buy_first: bool,
    pub(super) order_type: OrderType,
    pub(super) leg_gap: Duration,
    pub(super) kind: Kind,
    pub(super) validity: Validity,
    pub(super) product: ProductKind,
    pub(super) taken: [u32; BOX_LEGS],
}

pub(super) async fn work(
    journal: &mut Journal,
    book: &mut Book,
    working: &Working,
    quotes: &[Depth; BOX_LEGS],
    session: &mut Session,
) -> Result<()> {
    let mut liquidity = Liquidity::taken(working.legs.iter().zip(working.taken).zip(quotes).map(
        |((leg, units), depth)| {
            let shared = session.paper.consumed_on(leg.security_id, leg.side, depth);
            (leg.security_id, leg.side, units.max(shared))
        },
    ));
    let mode = book
        .get(&working.intent)
        .map(|held| held.entry.mode)
        .ok_or_else(|| anyhow::anyhow!("{} is not on the book", working.intent))?;
    let placer = session.placer_of(mode).ok_or_else(|| {
        anyhow::anyhow!(
            "{} opened live and no broker venue is attached, so it is not worked on paper",
            working.intent
        )
    })?;
    let venue = match placer {
        Placer::Paper => None,
        Placer::Live(venue) => Some(venue),
    };
    if let Some(venue) = venue {
        return super::live::send(journal, book, working, &venue, session).await;
    }
    let mut previous: Option<Side> = None;
    for at in dispatch_order(&working.legs, working.buy_first) {
        let leg = &working.legs[at];
        if leg.quantity_units == 0 || super::hedge::held_back(book, working, at) {
            continue;
        }
        if previous == Some(Side::Buy) && leg.side == Side::Sell && !working.leg_gap.is_zero() {
            tokio::time::sleep(working.leg_gap).await;
        }
        previous = Some(leg.side);
        let tag = correlation(&working.intent, working.phase, working.attempt, at);
        let leg_began = Instant::now();
        dispatched(journal, book, working, at, &tag).await?;
        session.note(LegStage::Dispatch, leg_began);
        let placing = Placing {
            working,
            at,
            tag: &tag,
            began: leg_began,
        };
        fill_on_paper(
            journal,
            book,
            &placing,
            &quotes[at],
            &mut liquidity,
            session,
        )
        .await?;
    }
    let worked: Vec<(LegIntent, Depth)> = working.legs.iter().copied().zip(*quotes).collect();
    session.paper.absorb(&liquidity, &worked);
    Ok(())
}

pub(super) async fn dispatched(
    journal: &mut Journal,
    book: &mut Book,
    working: &Working,
    at: usize,
    tag: &str,
) -> Result<()> {
    commit(
        journal,
        book,
        Event::Dispatched(Dispatched {
            intent: working.intent.clone(),
            phase: working.phase,
            leg: at,
            correlation: tag.to_owned(),
        }),
    )
    .await
    .map(|_| ())
}

struct Placing<'parts> {
    working: &'parts Working,
    at: usize,
    tag: &'parts str,
    began: Instant,
}

async fn fill_on_paper(
    journal: &mut Journal,
    book: &mut Book,
    placing: &Placing<'_>,
    depth: &Depth,
    liquidity: &mut Liquidity,
    session: &mut Session,
) -> Result<()> {
    let Placing {
        working,
        at,
        tag,
        began,
    } = placing;
    let at = *at;
    let leg = &working.legs[at];
    commit(
        journal,
        book,
        Event::Acknowledged(Acknowledged {
            intent: working.intent.clone(),
            phase: working.phase,
            leg: at,
            broker_ref: format!("paper-{tag}"),
        }),
    )
    .await?;
    session.note(LegStage::Acknowledged, *began);

    let outcome = liquidity.take(depth, leg);
    let mut first_fill = true;
    for (level, fill) in outcome.fills().enumerate() {
        commit(
            journal,
            book,
            Event::Fill(Fill {
                intent: working.intent.clone(),
                phase: working.phase,
                leg: at,
                fill_id: fill_id(&working.intent, working.phase, working.attempt, at, level),
                price_units: fill.price_units,
                quantity_units: fill.quantity_units,
            }),
        )
        .await?;
        if first_fill {
            session.note(LegStage::FirstFill, *began);
            first_fill = false;
        }
    }
    if outcome.filled_units > 0 {
        session.note(LegStage::FinalFill, *began);
    }
    if outcome.filled_units < leg.quantity_units {
        session.ended(&working.intent, working.phase, at, Ending::PaperShort);
        commit(
            journal,
            book,
            Event::Cancelled(Cancelled {
                intent: working.intent.clone(),
                phase: working.phase,
                leg: at,
            }),
        )
        .await?;
    }
    Ok(())
}
