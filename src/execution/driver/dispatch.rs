use std::time::{Duration, Instant};

use anyhow::Result;

use super::super::book::Book;
use super::super::journal::Journal;
use super::super::paper::Liquidity;
use super::super::plan::dispatch_order;
use super::super::records::{
    Acknowledged, BoxPhase, Cancelled, Dispatched, Event, Fill, LegIntent, correlation, fill_id,
};
use super::{Session, commit};
use crate::control::profiles::OrderType;
use crate::dhan_api::feed_packets::Depth;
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
}

pub(super) async fn work(
    journal: &mut Journal,
    book: &mut Book,
    working: &Working,
    quotes: &[Depth; BOX_LEGS],
    session: &mut Session,
) -> Result<()> {
    let mut liquidity = Liquidity::default();
    let Working {
        intent,
        phase,
        attempt,
        legs,
        buy_first,
        order_type,
        leg_gap,
    } = working;
    let mut previous: Option<Side> = None;
    for at in dispatch_order(legs, *buy_first) {
        if legs[at].quantity_units == 0 {
            continue;
        }
        if previous == Some(Side::Buy) && legs[at].side == Side::Sell && !leg_gap.is_zero() {
            tokio::time::sleep(*leg_gap).await;
        }
        previous = Some(legs[at].side);
        session.orders.pace().await?;
        session
            .order_seconds
            .push(crate::server::state::now_millis().div_euclid(1_000));
        let tag = correlation(intent, *phase, *attempt, at);
        let leg_began = Instant::now();
        commit(
            journal,
            book,
            Event::Dispatched(Dispatched {
                intent: intent.clone(),
                phase: *phase,
                leg: at,
                correlation: tag.clone(),
            }),
        )
        .await?;
        session.note(LegStage::Dispatch, leg_began);
        commit(
            journal,
            book,
            Event::Acknowledged(Acknowledged {
                intent: intent.clone(),
                phase: *phase,
                leg: at,
                broker_ref: format!("paper-{tag}"),
            }),
        )
        .await?;
        session.note(LegStage::Acknowledged, leg_began);

        let outcome = liquidity.take(&quotes[at], &legs[at], *order_type);
        let mut first_fill = true;
        for (level, fill) in outcome.fills().enumerate() {
            commit(
                journal,
                book,
                Event::Fill(Fill {
                    intent: intent.clone(),
                    phase: *phase,
                    leg: at,
                    fill_id: fill_id(intent, *phase, *attempt, at, level),
                    price_units: fill.price_units,
                    quantity_units: fill.quantity_units,
                }),
            )
            .await?;
            if first_fill {
                session.note(LegStage::FirstFill, leg_began);
                first_fill = false;
            }
        }
        if outcome.filled_units > 0 {
            session.note(LegStage::FinalFill, leg_began);
        }
        if outcome.filled_units < legs[at].quantity_units {
            commit(
                journal,
                book,
                Event::Cancelled(Cancelled {
                    intent: intent.clone(),
                    phase: *phase,
                    leg: at,
                }),
            )
            .await?;
        }
    }
    Ok(())
}
