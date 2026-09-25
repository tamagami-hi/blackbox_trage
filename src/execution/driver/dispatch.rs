use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::super::book::Book;
use super::super::journal::Journal;
use super::super::paper::Liquidity;
use super::super::plan::dispatch_order;
use super::super::records::{
    Acknowledged, BoxPhase, Cancelled, Dispatched, Event, Fill, LegIntent, Rejected, correlation,
    fill_id,
};
use super::super::retry::{Class, Ending, classify};
use super::super::venue::{Placed, Placer, Venue, VenueLeg};
use super::{Session, commit};
use crate::control::profiles::{OrderType, ProductKind, Validity};
use crate::dhan_api::feed_packets::Depth;
use crate::dhan_api::orders::request::Kind;
use crate::metrics::latency::LegStage;
use crate::strategy::box_math::BOX_LEGS;
use crate::strategy::depth::Side;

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
    let mut liquidity = Liquidity::taken(
        working
            .legs
            .iter()
            .zip(working.taken)
            .map(|(leg, units)| (leg.security_id, leg.side, units)),
    );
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
    let mut previous: Option<Side> = None;
    for at in dispatch_order(&working.legs, working.buy_first) {
        let leg = &working.legs[at];
        if leg.quantity_units == 0 {
            continue;
        }
        if previous == Some(Side::Buy) && leg.side == Side::Sell && !working.leg_gap.is_zero() {
            tokio::time::sleep(working.leg_gap).await;
        }
        previous = Some(leg.side);
        if matches!(placer, Placer::Live(_)) {
            session.orders.pace().await?;
            session
                .order_seconds
                .push(crate::server::state::now_millis().div_euclid(1_000));
        }
        let tag = correlation(&working.intent, working.phase, working.attempt, at);
        let leg_began = Instant::now();
        commit(
            journal,
            book,
            Event::Dispatched(Dispatched {
                intent: working.intent.clone(),
                phase: working.phase,
                leg: at,
                correlation: tag.clone(),
            }),
        )
        .await?;
        session.note(LegStage::Dispatch, leg_began);
        let placing = Placing {
            working,
            at,
            tag: &tag,
            began: leg_began,
        };
        let carry_on = match &placer {
            Placer::Paper => {
                fill_on_paper(
                    journal,
                    book,
                    &placing,
                    &quotes[at],
                    &mut liquidity,
                    session,
                )
                .await?;
                true
            }
            Placer::Live(venue) => place_live(journal, book, &placing, venue, session).await?,
        };
        if !carry_on {
            break;
        }
    }
    Ok(())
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

    let outcome = liquidity.take(depth, leg, working.order_type);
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

async fn place_live(
    journal: &mut Journal,
    book: &mut Book,
    placing: &Placing<'_>,
    venue: &Arc<dyn Venue>,
    session: &mut Session,
) -> Result<bool> {
    let Placing {
        working,
        at,
        tag,
        began,
    } = placing;
    let (at, began) = (*at, *began);
    let leg = &working.legs[at];
    let placed = venue
        .place(VenueLeg {
            correlation: (*tag).to_owned(),
            kind: working.kind,
            side: leg.side,
            security_id: leg.security_id,
            limit_units: leg.limit_units,
            quantity_units: leg.quantity_units,
            order_type: working.order_type,
            validity: working.validity,
            product: working.product,
        })
        .await;
    let (broker_ref, refusal) = match placed {
        Placed::Accepted { broker_ref } => (Some(broker_ref), None),
        Placed::Rejected {
            broker_ref,
            code,
            detail,
        } if classify(&Ending::Placement {
            code: code.clone(),
            reason: Some(detail.clone()),
        }) != Class::ReadFirst =>
        {
            session.ended(
                &working.intent,
                working.phase,
                at,
                Ending::Placement {
                    code: code.clone(),
                    reason: Some(detail.clone()),
                },
            );
            (
                broker_ref,
                Some(code.map_or_else(|| detail.clone(), |code| format!("{code}: {detail}"))),
            )
        }
        Placed::Rejected { detail, .. } | Placed::Unknown(detail) => {
            eprintln!(
                "{} {} leg {at} is unknown after placement and stays so until the broker \
                 names it: {detail}",
                working.intent,
                working.phase.label()
            );
            return Ok(false);
        }
    };
    if let Some(broker_ref) = broker_ref {
        commit(
            journal,
            book,
            Event::Acknowledged(Acknowledged {
                intent: working.intent.clone(),
                phase: working.phase,
                leg: at,
                broker_ref,
            }),
        )
        .await?;
        session.note(LegStage::Acknowledged, began);
    }
    let Some(detail) = refusal else {
        return Ok(true);
    };
    commit(
        journal,
        book,
        Event::Rejected(Rejected {
            intent: working.intent.clone(),
            phase: working.phase,
            leg: at,
            detail,
        }),
    )
    .await?;
    Ok(false)
}
