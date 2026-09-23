use anyhow::{Result, bail};

use super::book::Book;
use super::journal::Journal;
use super::paper::Liquidity;
use super::plan::dispatch_order;
use super::records::{
    Acknowledged, BoxPhase, Cancelled, Dispatched, Event, Fill, LegIntent, MAX_CORRELATION_CHARS,
    Record, correlation, fill_id,
};
use crate::strategy::box_math::{BOX_LEGS, LegQuote};

pub(super) struct Working {
    pub(super) intent: String,
    pub(super) phase: BoxPhase,
    pub(super) attempt: u32,
    pub(super) legs: [LegIntent; BOX_LEGS],
    pub(super) buy_first: bool,
}

pub(super) async fn work(
    journal: &mut Journal,
    book: &mut Book,
    session: &Working,
    quotes: &[LegQuote; BOX_LEGS],
) -> Result<()> {
    let mut liquidity = Liquidity::default();
    let Working {
        intent,
        phase,
        attempt,
        legs,
        buy_first,
    } = session;
    for at in dispatch_order(legs, *buy_first) {
        let tag = correlation(intent, *phase, *attempt, at);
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

        let outcome = liquidity.take(&quotes[at].depth, &legs[at]);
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

pub(super) async fn commit(journal: &mut Journal, book: &mut Book, event: Event) -> Result<Record> {
    let label = event.label();
    let widest = correlation_width(&event);
    if widest > MAX_CORRELATION_CHARS {
        bail!("a correlation id of {widest} characters exceeds what the broker accepts");
    }
    let intent = event.intent().to_owned();
    let record = journal
        .append(crate::server::state::now_millis(), event)
        .await?;
    match book.apply(&record) {
        Ok(()) => {}
        Err(refusal) => bail!("the reducer refused {label}: {}", refusal.describe()),
    }
    println!("    #{:<3} {label:<13} {intent}", record.seq);
    Ok(record)
}

fn correlation_width(event: &Event) -> usize {
    match event {
        Event::Dispatched(record) => record.correlation.chars().count(),
        _ => 0,
    }
}
