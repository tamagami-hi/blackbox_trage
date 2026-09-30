use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use tokio::task::JoinHandle;

use super::super::book::Book;
use super::super::journal::Journal;
use super::super::plan::dispatch_order;
use super::super::records::{Acknowledged, Event, Rejected, correlation};
use super::super::retry::{Class, Ending, classify};
use super::super::venue::{Placed, Venue, VenueLeg};
use super::dispatch::{Working, dispatched};
use super::{Session, commit};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::market::clock::elapsed_us;
use crate::metrics::latency::LegStage;

struct Sent {
    at: usize,
    reply: JoinHandle<(Placed, u64)>,
}

pub(super) async fn send(
    journal: &mut Journal,
    book: &mut Book,
    working: &Working,
    venue: &Arc<dyn Venue>,
    session: &mut Session,
) -> Result<()> {
    let mut sent: Vec<Sent> = Vec::with_capacity(BOX_LEGS);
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
        session.orders.pace().await?;
        session
            .order_seconds
            .push(crate::server::state::now_millis().div_euclid(1_000));
        let tag = correlation(&working.intent, working.phase, working.attempt, at);
        let began = Instant::now();
        dispatched(journal, book, working, at, &tag).await?;
        session.note(LegStage::Dispatch, began);
        let request = VenueLeg {
            correlation: tag,
            kind: working.kind,
            side: leg.side,
            security_id: leg.security_id,
            limit_units: leg.limit_units,
            quantity_units: leg.quantity_units,
            order_type: working.order_type,
            validity: working.validity,
            product: working.product,
        };
        let venue = Arc::clone(venue);
        sent.push(Sent {
            at,
            reply: tokio::spawn(async move {
                let placed = venue.place(request).await;
                (placed, elapsed_us(began))
            }),
        });
    }
    for Sent { at, reply } in sent {
        let (placed, acknowledged_us) = reply.await.unwrap_or_else(|error| {
            (
                Placed::Unknown(format!("the placement task did not finish: {error}")),
                0,
            )
        });
        settle(journal, book, working, at, placed, acknowledged_us, session).await?;
    }
    Ok(())
}

async fn settle(
    journal: &mut Journal,
    book: &mut Book,
    working: &Working,
    at: usize,
    placed: Placed,
    acknowledged_us: u64,
    session: &mut Session,
) -> Result<()> {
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
            return Ok(());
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
        session
            .timings
            .push((LegStage::Acknowledged, acknowledged_us));
    }
    let Some(detail) = refusal else {
        return Ok(());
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
    .await
    .map(|_| ())
}
