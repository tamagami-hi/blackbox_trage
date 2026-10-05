use std::collections::BTreeSet;

use super::confirm::{confirm_entry, confirm_unwind, refused_exit, unread_exit};
use super::exact::{Books, Measure, Note, Quote, Quoted, unquoted_note};
use super::measure::{measured, measured_early};
use super::poll::Track;
use super::retry::confirm_retry;
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::orders::{Command, EntryOrder, RetryPaused};
use crate::box_arbitrage::execution::records::{
    EntrySources, QUOTED_LEVELS, QuotedBook, SourcedLeg,
};
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Forced};
use crate::common::depth::Side;
use crate::common::money::Money;
use crate::dhan::quotes::{MAX_BOXES_PER_QUOTE, MAX_CONTRACTS_PER_QUOTE, Quotes, Traded};
use crate::market_data::spots::{Carrier, SpotDesk};
use crate::server::state::now_millis;
use crate::telegram::{Notice, Topic};

pub(crate) fn quote_ids(command: &Command) -> Option<[i32; BOX_LEGS]> {
    match command {
        Command::Enter(order) => Some(order.proposal.identity.security_ids),
        Command::Retry(order) => Some(order.check.held.security_ids),
        Command::Exit(order) => Some(order.security_ids),
        Command::Unwind(order) => Some(order.legs.map(|leg| leg.security_id)),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub(crate) struct Gathered {
    pub(crate) waiting: Vec<Ticketed>,
    boxes: usize,
    contracts: BTreeSet<i32>,
    spots: usize,
}

impl Gathered {
    pub(crate) fn keeping_room_for(spots: usize) -> Self {
        Self {
            spots,
            ..Self::default()
        }
    }

    fn contract_room(&self) -> usize {
        MAX_CONTRACTS_PER_QUOTE.saturating_sub(self.spots)
    }

    fn box_room(&self) -> usize {
        MAX_BOXES_PER_QUOTE.min(self.contract_room() / BOX_LEGS)
    }

    pub(crate) fn take(&mut self, queued: Ticketed) {
        if let Some(ids) = quote_ids(&queued.command) {
            self.boxes += 1;
            self.contracts.extend(ids);
        }
        self.waiting.push(queued);
    }

    pub(crate) fn room_for(&self, command: &Command) -> bool {
        quote_ids(command).is_none_or(|ids| self.room_for_legs(ids))
    }

    pub(crate) fn room_for_legs(&self, ids: [i32; BOX_LEGS]) -> bool {
        if self.boxes >= self.box_room() {
            return false;
        }
        let mut union = self.contracts.clone();
        union.extend(ids);
        union.len() <= self.contract_room()
    }

    pub(crate) fn ride(&mut self, ids: [i32; BOX_LEGS]) {
        self.boxes += 1;
        self.contracts.extend(ids);
    }

    pub(crate) fn ids(&self) -> Vec<i32> {
        self.contracts.iter().copied().collect()
    }
}

fn books_for(books: &Books, ids: [i32; BOX_LEGS]) -> Quoted {
    let read = match books {
        Books::Read(read) => read,
        Books::Unquoted(detail) | Books::Refused(detail) => {
            return Quoted::Unquoted(detail.clone());
        }
        Books::Held { detail, until_ms } => {
            return Quoted::Held {
                detail: detail.clone(),
                until_ms: *until_ms,
            };
        }
    };
    let mut found = [crate::dhan::feed_packets::Depth::default(); BOX_LEGS];
    for (book, id) in found.iter_mut().zip(ids) {
        match read.read.get(&id) {
            Some(depth) => *book = *depth,
            None => return Quoted::Unquoted(read.why_not(id)),
        }
    }
    Quoted::Depths(Box::new(found))
}

fn proven(
    order: EntryOrder,
    quoted: &[crate::dhan::feed_packets::Depth; BOX_LEGS],
    books: &Books,
    ids: [i32; BOX_LEGS],
    report: &impl Fn(Note),
) -> Staged {
    let traded = match books {
        Books::Read(quotes) => super::proof::traded_for(quotes, ids),
        _ => [None; BOX_LEGS],
    };
    let now_ms = now_millis();
    match super::proof::unproven(&order, &traded, now_ms / 1_000) {
        None => Staged::Measuring(Box::new(order)),
        Some(detail) => {
            let refusal = super::proof::unproven_refusal(&order, quoted, &detail, now_ms);
            report(Note::Execution(refusal.detail.clone()));
            Staged::Ready(Command::QuoteRefused(refusal))
        }
    }
}

pub(crate) enum Staged {
    Ready(Command),
    Measuring(Box<EntryOrder>),
}

fn quoted_book(
    leg: &crate::box_arbitrage::execution::orders::ProposedLeg,
    traded: Option<Traded>,
) -> QuotedBook {
    let mut resting = [[0; 2]; QUOTED_LEVELS];
    for (kept, level) in resting.iter_mut().zip(&leg.depth) {
        let side = match leg.side {
            Side::Buy => level.ask,
            Side::Sell => level.bid,
        };
        *kept = [side.price_units.unwrap_or(0), i64::from(side.quantity)];
    }
    QuotedBook {
        resting,
        last_price_units: traded.and_then(|trade| trade.last_price_units),
        last_trade_at_s: traded.and_then(|trade| trade.last_trade_at_s),
        volume: traded.and_then(|trade| trade.volume),
    }
}

fn sources_of(
    (feed_turnovers, feed_net): ([Money; BOX_LEGS], Money),
    quoted: &EntryOrder,
    read: Option<(&Quotes, [i32; BOX_LEGS])>,
) -> EntrySources {
    let legs = &quoted.proposal.legs;
    let traded = read.map(|(quotes, ids)| super::proof::traded_for(quotes, ids));
    EntrySources {
        feed_net_units: feed_net.units(),
        quote_net_units: Some(quoted.proposal.expected_net.units()),
        legs: std::array::from_fn(|at| SourcedLeg {
            feed_turnover_units: feed_turnovers[at].units(),
            quote_turnover_units: Some(legs[at].reference_turnover.units()),
            quoted: traded.map(|traded| quoted_book(&legs[at], traded[at])),
        }),
        quoted_at_ms: read.and_then(|(quotes, _)| quotes.at_ms),
    }
}

fn confirm_one(queued: Command, books: &Books, report: &impl Fn(Note)) -> Staged {
    let Some(ids) = quote_ids(&queued) else {
        return Staged::Ready(queued);
    };
    let quoted = books_for(books, ids);
    match queued {
        Command::Enter(order) => match quoted.unread() {
            None => match quoted {
                Quoted::Depths(read) => match confirm_entry(*order, &read) {
                    Ok(order) => proven(order, &read, books, ids, report),
                    Err(refusal) => {
                        report(Note::Execution(refusal.detail.clone()));
                        Staged::Ready(Command::QuoteRefused(refusal))
                    }
                },
                _ => Staged::Ready(Command::Enter(order)),
            },
            Some((detail, until_ms)) => {
                report(unquoted_note(until_ms, detail));
                let refusal = super::confirm::unread(
                    &order,
                    until_ms,
                    &format!("Dhan's quote could not be read: {detail}"),
                );
                report(Note::Execution(refusal.detail.clone()));
                Staged::Ready(Command::QuoteRefused(refusal))
            }
        },
        Command::Retry(order) => match quoted {
            Quoted::Depths(read) => {
                let decided = confirm_retry(*order, &read);
                if let Command::Rewind(intent, reason) = &decided {
                    report(Note::Execution(format!(
                        "{intent} rewinds instead of retrying: {}",
                        reason.detail()
                    )));
                }
                Staged::Ready(decided)
            }
            Quoted::Held { detail, until_ms } => {
                report(unquoted_note(Some(until_ms), &detail));
                report(Note::Execution(format!(
                    "{} waits out Dhan's quote pause before its retry is quoted again, while \
                     the fail-safe keeps watching its fills",
                    order.intent
                )));
                Staged::Ready(Command::RetryPaused(RetryPaused {
                    intent: std::sync::Arc::clone(&order.intent),
                    attempt: order.attempt,
                    until_ms,
                }))
            }
            Quoted::Unquoted(detail) => {
                report(unquoted_note(None, &detail));
                report(Note::Execution(format!(
                    "{} rewinds instead of retrying: {}",
                    order.intent,
                    RewindReason::Unquoted.detail()
                )));
                Staged::Ready(Command::Rewind(
                    std::sync::Arc::clone(&order.intent),
                    RewindReason::Unquoted,
                ))
            }
        },
        Command::Unwind(order) => match quoted {
            Quoted::Depths(read) => {
                Staged::Ready(Command::Unwind(Box::new(confirm_unwind(*order, &read))))
            }
            unread => {
                if let Some((detail, until_ms)) = unread.unread() {
                    report(unquoted_note(until_ms, detail));
                }
                report(Note::Execution(format!(
                    "{} unwinds on the feed's book: Dhan's quote could not be read",
                    order.intent
                )));
                Staged::Ready(Command::Unwind(order))
            }
        },
        Command::Exit(order) => {
            let confirmed = match quoted.unread() {
                None => match quoted {
                    Quoted::Depths(read) => super::confirm::confirm_exit(*order, &read),
                    _ => Err(refused_exit(&order, None, "Dhan's quote could not be read")),
                },
                Some((detail, until_ms))
                    if !matches!(order.basis.forced, Forced::No | Forced::Manual) =>
                {
                    report(unquoted_note(until_ms, detail));
                    report(Note::Execution(format!(
                        "{} exits on the feed's book: Dhan's quote could not be read",
                        order.intent
                    )));
                    Ok(*order)
                }
                Some((detail, until_ms)) => {
                    report(unquoted_note(until_ms, detail));
                    Err(unread_exit(
                        &order,
                        until_ms,
                        &format!("Dhan's quote could not be read: {detail}"),
                    ))
                }
            };
            match confirmed {
                Ok(order) => Staged::Ready(Command::Exit(Box::new(order))),
                Err(refusal) => {
                    report(Note::Execution(refusal.detail.clone()));
                    Staged::Ready(Command::QuoteRefused(refusal))
                }
            }
        }
        other => Staged::Ready(other),
    }
}

pub(crate) fn riding_stopped(detail: &str) -> Notice {
    Notice::problem(
        Topic::Feed,
        "Dhan refused a quote carrying the spots, so they stop riding the quotes for today",
    )
    .error(detail.to_owned())
    .next(
        "the selector's own spot call carries them each interval instead; the day's reset lets \
         them ride again",
    )
}

async fn quoted(
    stage: &impl Quote,
    (ids, room): (&[i32], usize),
    desk: &SpotDesk,
    report: &impl Fn(Note),
) -> Books {
    let riding = desk.claim(tokio::time::Instant::now(), room, Carrier::Quote);
    let books = stage
        .quote_many(ids, riding.as_deref().unwrap_or_default())
        .await;
    if riding.is_some() {
        match &books {
            Books::Read(quotes) => {
                desk.absorb(&quotes.spots, tokio::time::Instant::now(), now_millis());
            }
            Books::Refused(detail) => {
                if desk.stop_riding() {
                    let notice = riding_stopped(detail);
                    report(Note::Problem(
                        notice.render(crate::market::clock::now_seconds()),
                    ));
                    notice.send();
                }
            }
            Books::Unquoted(_) | Books::Held { .. } => desk.release(),
        }
    }
    books
}

pub(crate) async fn priced(
    gathered: Gathered,
    stage: &(impl Measure + Quote + Track),
    desk: &SpotDesk,
    report: &impl Fn(Note),
) -> Vec<Ticketed> {
    let ids = gathered.ids();
    let early_orders: Vec<(u64, EntryOrder)> = gathered
        .waiting
        .iter()
        .filter_map(|queued| match &queued.command {
            Command::Enter(order) => Some((queued.ticket, (**order).clone())),
            _ => None,
        })
        .collect();
    let (books, early) = tokio::join!(
        async {
            if ids.is_empty() {
                Books::Read(crate::dhan::quotes::Quotes::default())
            } else {
                quoted(stage, (&ids, gathered.spots), desk, report).await
            }
        },
        measured_early(early_orders, stage)
    );
    if let Books::Read(read) = &books
        && !read.read.is_empty()
    {
        stage.tracked(&read.read, now_millis());
    }
    let staged: Vec<(u64, Staged)> = gathered
        .waiting
        .into_iter()
        .map(|queued| {
            let fed = match &queued.command {
                Command::Enter(order) => Some((
                    order.proposal.legs.map(|leg| leg.reference_turnover),
                    order.proposal.expected_net,
                )),
                _ => None,
            };
            let ids = quote_ids(&queued.command);
            let mut staged = confirm_one(queued.command, &books, report);
            if let (Staged::Measuring(order), Some(fed)) = (&mut staged, fed) {
                let read = match (&books, ids) {
                    (Books::Read(quotes), Some(ids)) => Some((quotes, ids)),
                    _ => None,
                };
                order.sources = Some(Box::new(sources_of(fed, order, read)));
            }
            (queued.ticket, staged)
        })
        .collect();
    measured(staged, stage, report, &early).await
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/batch/mod.rs"]
mod tests;
