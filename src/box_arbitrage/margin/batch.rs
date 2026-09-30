use std::collections::BTreeSet;

use super::agreement::{self, Compare, Held, Verdict};
use super::confirm::{confirm_entry, confirm_unwind, refused_exit, unread_exit};
use super::exact::{Books, Exact, Measure, Note, Quote, Quoted, settle, unquoted_note};
use super::poll::Track;
use super::retry::confirm_retry;
use super::twenty::{confirm_on_twenty, sources_on_twenty};
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::orders::{Command, EntryOrder, RetryPaused};
use crate::box_arbitrage::execution::rewind::RewindReason;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Forced};
use crate::dhan::quotes::{MAX_BOXES_PER_QUOTE, MAX_CONTRACTS_PER_QUOTE};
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

enum Staged {
    Ready(Command),
    Measuring(Box<EntryOrder>),
}

fn confirm_one(
    queued: Command,
    books: &Books,
    held: (&Held, &Held),
    report: &impl Fn(Note),
) -> Staged {
    let Some(ids) = quote_ids(&queued) else {
        return Staged::Ready(queued);
    };
    let quoted = books_for(books, ids);
    match queued {
        Command::Enter(order) => match quoted.unread() {
            None => match quoted {
                Quoted::Depths(read) => match confirm_entry(*order, &read) {
                    Ok(order) => Staged::Measuring(Box::new(order)),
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
                    Quoted::Depths(read) => {
                        let deeper = agreement::freshest(ids, held);
                        super::confirm::confirm_exit(*order, &read, &deeper)
                    }
                    _ => Err(refused_exit(&order, None, "Dhan's quote could not be read")),
                },
                Some((detail, until_ms)) if order.basis.forced != Forced::No => {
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

async fn measured(
    staged: Vec<(u64, Staged)>,
    stage: &impl Measure,
    report: &impl Fn(Note),
) -> Vec<Ticketed> {
    let mut entries = Vec::new();
    for (_, item) in &staged {
        if let Staged::Measuring(order) = item {
            entries.push(order.as_ref());
        }
    }
    let exact = futures_util::future::join_all(entries.iter().map(|order| stage.measure(order)))
        .await
        .into_iter();
    let mut exact = exact.collect::<Vec<Exact>>().into_iter();

    let mut forwarded = Vec::with_capacity(staged.len());
    for (ticket, item) in staged {
        let command = match item {
            Staged::Ready(command) => command,
            Staged::Measuring(order) => {
                let exact = exact.next().unwrap_or_else(|| {
                    Exact::Unmeasured("the margin measure was not answered".to_owned())
                });
                match &exact {
                    Exact::Throttled(detail) => report(super::exact::paused(
                        crate::dhan::pacing::Bucket::of_margin_calculator(),
                        detail,
                    )),
                    Exact::Unmeasured(_) | Exact::Measured(_) => {}
                }
                let settled = settle(*order, &exact);
                if let Command::QuoteRefused(refusal) = &settled {
                    report(Note::Execution(refusal.detail.clone()));
                }
                settled
            }
        };
        forwarded.push(Ticketed { ticket, command });
    }
    forwarded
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

pub(crate) async fn unquoted(
    batch: Vec<Ticketed>,
    stage: &(impl Measure + Compare),
    report: &impl Fn(Note),
) -> Vec<Ticketed> {
    let sent = stage.latest();
    let staged: Vec<(u64, Staged)> = batch
        .into_iter()
        .map(|queued| {
            let Command::Enter(order) = queued.command else {
                return (queued.ticket, Staged::Ready(queued.command));
            };
            let fed = (
                order.proposal.legs.map(|leg| leg.reference_turnover),
                order.proposal.expected_net,
            );
            match confirm_on_twenty(*order, sent.as_deref()) {
                Ok((mut order, read)) => {
                    order.sources = Some(Box::new(sources_on_twenty(fed, &read, &order)));
                    (queued.ticket, Staged::Measuring(Box::new(order)))
                }
                Err(refusal) => {
                    report(Note::Execution(refusal.detail.clone()));
                    (queued.ticket, Staged::Ready(Command::QuoteRefused(refusal)))
                }
            }
        })
        .collect();
    drop(sent);
    measured(staged, stage, report).await
}

pub(crate) async fn priced(
    gathered: Gathered,
    stage: &(impl Measure + Quote + Compare + Track),
    desk: &SpotDesk,
    report: &impl Fn(Note),
) -> Vec<Ticketed> {
    let ids = gathered.ids();
    let sent = (!ids.is_empty()).then(|| stage.latest()).flatten();
    let verdicts: Vec<Verdict> = gathered
        .waiting
        .iter()
        .map(|queued| agreement::verdict(&queued.command, sent.as_deref()))
        .collect();
    let at_send = agreement::held(sent.as_deref(), &ids);
    drop(sent);
    let books = if ids.is_empty() {
        Books::Read(crate::dhan::quotes::Quotes::default())
    } else {
        quoted(stage, (&ids, gathered.spots), desk, report).await
    };
    if let Books::Read(read) = &books
        && !read.read.is_empty()
    {
        stage.tracked(&read.read, now_millis());
    }
    let answered = (!ids.is_empty()).then(|| stage.latest()).flatten();
    let at_answer = agreement::held(answered.as_deref(), &ids);
    drop(answered);
    let mut agreed = agreement::contracts(&books, &at_send, &at_answer, now_millis());
    let staged: Vec<(u64, Staged)> = gathered
        .waiting
        .into_iter()
        .zip(verdicts)
        .map(|(queued, verdict)| {
            let read = quote_ids(&queued.command)
                .is_some_and(|ids| matches!(books_for(&books, ids), Quoted::Depths(_)));
            let fed = match &queued.command {
                Command::Enter(order) => Some((
                    order.proposal.legs.map(|leg| leg.reference_turnover),
                    order.proposal.expected_net,
                )),
                _ => None,
            };
            let mut staged = confirm_one(queued.command, &books, (&at_send, &at_answer), report);
            let quote_net = match &mut staged {
                Staged::Measuring(order) => {
                    if let Some(fed) = fed {
                        order.sources = Some(Box::new(agreement::sources_of(fed, verdict, order)));
                    }
                    Some(order.proposal.expected_net)
                }
                Staged::Ready(_) => None,
            };
            if read {
                agreed.entry(verdict, quote_net);
            }
            (queued.ticket, staged)
        })
        .collect();
    if !agreed.is_empty() {
        stage.compared(&agreed);
    }
    measured(staged, stage, report).await
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/batch.rs"]
mod tests;
