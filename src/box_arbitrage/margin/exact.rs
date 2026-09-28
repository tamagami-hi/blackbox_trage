use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::Client;
use tokio::sync::mpsc;

use super::confirm::{
    confirm_entry, confirm_exit, confirm_retry, confirm_unwind, refused_exit, unread, unread_exit,
};
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::orders::{
    Command, EntryOrder, ExitOrder, MarginHeld, MarginHold, MarginRefusal,
};
use crate::box_arbitrage::execution::records::MarginBasis;
use crate::box_arbitrage::margin::table::BoxKey;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Forced};
use crate::common::money::Money;
use crate::dhan::dhan_oauth::cached_credentials;
use crate::dhan::feed_packets::Depth;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::margin_calculator::{Asking, Holding, MarginKey, fetch};
use crate::dhan::pacing::{self, Bucket, Pacer, Priority};
use crate::dhan::quotes::{QuoteAsk, depths};
use crate::server::state::now_millis;

const EXACT_TIMEOUT: Duration = Duration::from_secs(3);
const QUOTE_TIMEOUT: Duration = Duration::from_secs(2);
const QUOTE_PERMIT_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Exact {
    Measured(Money),
    Unmeasured(String),
    Throttled(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Note {
    Execution(String),
    Problem(String),
}

pub(crate) fn paused(bucket: Bucket, detail: &str) -> Note {
    Note::Problem(format!(
        "Dhan answered 429 on the {} category: no call is made there for {}s ({}); {detail}",
        bucket.label(),
        pacing::pause().as_secs(),
        pacing::pause_evidence()
    ))
}

pub(crate) struct ExactStage {
    pub(crate) client: Client,
    pub(crate) pacer: Pacer,
    pub(crate) segment: ExchangeSegment,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Quoted {
    Depths(Box<[Depth; BOX_LEGS]>),
    Unquoted(String),
    Held { detail: String, until_ms: i64 },
}

impl Quoted {
    fn held(detail: String) -> Self {
        Self::Held {
            detail,
            until_ms: now_millis() + pacing::pause().as_millis() as i64,
        }
    }

    fn unread(&self) -> Option<(&str, Option<i64>)> {
        match self {
            Self::Depths(_) => None,
            Self::Unquoted(detail) => Some((detail, None)),
            Self::Held { detail, until_ms } => Some((detail, Some(*until_ms))),
        }
    }
}

pub(crate) trait Measure {
    fn measure<'call>(&'call self, order: &'call EntryOrder) -> BoxFuture<'call, Exact>;
}

pub(crate) trait Quote {
    fn quote(&self, security_ids: [i32; BOX_LEGS]) -> BoxFuture<'_, Quoted>;
}

impl Measure for ExactStage {
    fn measure<'call>(&'call self, order: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        Box::pin(self.exact(order))
    }
}

impl Quote for ExactStage {
    fn quote(&self, security_ids: [i32; BOX_LEGS]) -> BoxFuture<'_, Quoted> {
        Box::pin(self.quoted(security_ids))
    }
}

impl ExactStage {
    async fn exact(&self, order: &EntryOrder) -> Exact {
        let Some(credentials) = cached_credentials().await else {
            return Exact::Unmeasured("no Dhan session is cached".to_owned());
        };
        if !self
            .pacer
            .permit(Bucket::of_margin_calculator(), Priority::Critical)
            .await
        {
            return Exact::Unmeasured("the rate pacer is gone".to_owned());
        }
        let asking = Asking {
            client: &self.client,
            client_id: &credentials.client_id,
            access_token: &credentials.access_token,
            segment: self.segment,
            holding: Holding::WithPositionsAndOrders,
            timeout: EXACT_TIMEOUT,
        };
        match fetch(&asking, &key_of(order)).await {
            Ok(total) => Exact::Measured(total),
            Err(refusal) if refusal.throttled() => {
                self.pacer
                    .note_throttled(Bucket::of_margin_calculator())
                    .await;
                Exact::Throttled(refusal.into_detail())
            }
            Err(refusal) => Exact::Unmeasured(refusal.into_detail()),
        }
    }

    async fn quoted(&self, security_ids: [i32; BOX_LEGS]) -> Quoted {
        let Some(credentials) = cached_credentials().await else {
            return Quoted::Unquoted("no Dhan session is cached".to_owned());
        };
        if !self
            .pacer
            .permit_within(Bucket::Quote, Priority::Critical, QUOTE_PERMIT_WAIT)
            .await
        {
            return Quoted::held(format!(
                "no quote permit came within {}s, so Dhan's rate limit is still in force",
                QUOTE_PERMIT_WAIT.as_secs()
            ));
        }
        let ask = QuoteAsk {
            client: &self.client,
            client_id: &credentials.client_id,
            access_token: &credentials.access_token,
            segment: self.segment,
            timeout: QUOTE_TIMEOUT,
        };
        let found = match depths(&ask, &security_ids).await {
            Ok(found) => found,
            Err(refusal) if refusal.throttled() => {
                self.pacer.note_throttled(Bucket::Quote).await;
                return Quoted::held(refusal.into_detail());
            }
            Err(refusal) => return Quoted::Unquoted(refusal.into_detail()),
        };
        let mut books = [Depth::default(); BOX_LEGS];
        for (book, id) in books.iter_mut().zip(security_ids) {
            let Some(depth) = found.get(&id) else {
                return Quoted::Unquoted(format!("Dhan's quote left out {id}"));
            };
            *book = *depth;
        }
        Quoted::Depths(Box::new(books))
    }
}

pub(crate) fn key_of(order: &EntryOrder) -> MarginKey {
    MarginKey {
        contract_ids: order.proposal.identity.security_ids,
        direction: order.proposal.direction,
        quantity: order.proposal.quantity.units(),
        product: order.execution.product,
        limit_units: std::array::from_fn(|at| order.proposal.legs[at].limit.units()),
    }
}

pub(crate) fn settle(mut order: EntryOrder, exact: &Exact) -> Command {
    let Exact::Measured(amount) = exact else {
        return Command::Enter(Box::new(order));
    };
    if let Some(headroom) = order.margin.headroom
        && *amount > headroom
    {
        return Command::MarginRefused(Box::new(MarginRefusal {
            box_key: order.proposal.identity.box_key.clone(),
            exact: *amount,
            headroom,
            held: MarginHeld {
                key: BoxKey {
                    symbol: Arc::from(order.proposal.identity.symbol.as_str()),
                    expiry: Arc::from(order.proposal.identity.expiry.as_str()),
                    lower_strike_units: order.proposal.identity.lower_strike_units,
                    upper_strike_units: order.proposal.identity.upper_strike_units,
                    direction: order.proposal.direction,
                    product: order.execution.product,
                },
                quantity_units: order.proposal.quantity.units(),
                exact: *amount,
                at_ms: now_millis(),
            },
        }));
    }
    order.margin = MarginHold {
        amount: *amount,
        basis: MarginBasis::Exact,
        ..order.margin
    };
    Command::Enter(Box::new(order))
}

pub(crate) async fn run(
    stage: ExactStage,
    inbound: mpsc::Receiver<Ticketed>,
    outbound: mpsc::Sender<Ticketed>,
    report: impl Fn(Note),
) {
    forward(inbound, outbound, &stage, report).await;
}

pub(crate) async fn forward(
    mut inbound: mpsc::Receiver<Ticketed>,
    outbound: mpsc::Sender<Ticketed>,
    stage: &(impl Measure + Quote),
    report: impl Fn(Note),
) {
    while let Some(Ticketed { ticket, command }) = inbound.recv().await {
        let command = confirmed(command, stage, &report).await;
        if outbound.send(Ticketed { ticket, command }).await.is_err() {
            return;
        }
    }
}

async fn confirmed(
    command: Command,
    stage: &(impl Measure + Quote),
    report: &impl Fn(Note),
) -> Command {
    match command {
        Command::Enter(order) => enter(*order, stage, report).await,
        Command::Retry(order) => {
            let quoted = stage.quote(order.check.held.security_ids).await;
            match quoted.unread() {
                None => {
                    let Quoted::Depths(books) = quoted else {
                        return Command::Rewind(Arc::clone(&order.intent));
                    };
                    let decided = confirm_retry(*order, &books);
                    if let Command::Rewind(intent) = &decided {
                        report(Note::Execution(format!(
                            "{intent} rewinds instead of retrying: at Dhan's quote the retry no \
                             longer holds its share of the expected net"
                        )));
                    }
                    decided
                }
                Some((detail, until_ms)) => {
                    report(unquoted_note(until_ms, detail));
                    report(Note::Execution(format!(
                        "{} rewinds instead of retrying: Dhan's quote could not be read",
                        order.intent
                    )));
                    Command::Rewind(Arc::clone(&order.intent))
                }
            }
        }
        Command::Exit(order) => exit(*order, stage, report).await,
        Command::Unwind(order) => {
            let quoted = stage.quote(order.legs.map(|leg| leg.security_id)).await;
            match quoted {
                Quoted::Depths(books) => Command::Unwind(Box::new(confirm_unwind(*order, &books))),
                unread => {
                    if let Some((detail, until_ms)) = unread.unread() {
                        report(unquoted_note(until_ms, detail));
                    }
                    report(Note::Execution(format!(
                        "{} unwinds on the feed's book: Dhan's quote could not be read",
                        order.intent
                    )));
                    Command::Unwind(order)
                }
            }
        }
        other => other,
    }
}

async fn exit(order: ExitOrder, stage: &impl Quote, report: &impl Fn(Note)) -> Command {
    let quoted = stage.quote(order.security_ids).await;
    let confirmed = match quoted.unread() {
        None => match quoted {
            Quoted::Depths(books) => confirm_exit(order, &books),
            _ => Err(refused_exit(&order, None, "Dhan's quote could not be read")),
        },
        Some((detail, until_ms)) if order.basis.forced != Forced::No => {
            report(unquoted_note(until_ms, detail));
            report(Note::Execution(format!(
                "{} exits on the feed's book: Dhan's quote could not be read",
                order.intent
            )));
            Ok(order)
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
        Ok(order) => Command::Exit(Box::new(order)),
        Err(refusal) => {
            report(Note::Execution(refusal.detail.clone()));
            Command::QuoteRefused(refusal)
        }
    }
}

fn unquoted_note(until_ms: Option<i64>, detail: &str) -> Note {
    match until_ms {
        Some(_) => paused(Bucket::Quote, detail),
        None => Note::Execution(format!("Dhan's quote could not be read: {detail}")),
    }
}

async fn enter(
    order: EntryOrder,
    stage: &(impl Measure + Quote),
    report: &impl Fn(Note),
) -> Command {
    let quoted = stage.quote(order.proposal.identity.security_ids).await;
    let confirmed = match quoted.unread() {
        None => match quoted {
            Quoted::Depths(books) => confirm_entry(order, &books),
            _ => Err(unread(&order, None, "Dhan's quote could not be read")),
        },
        Some((detail, until_ms)) => {
            report(unquoted_note(until_ms, detail));
            Err(unread(
                &order,
                until_ms,
                &format!("Dhan's quote could not be read: {detail}"),
            ))
        }
    };
    let order = match confirmed {
        Ok(order) => order,
        Err(refusal) => {
            report(Note::Execution(refusal.detail.clone()));
            return Command::QuoteRefused(refusal);
        }
    };
    let exact = stage.measure(&order).await;
    match &exact {
        Exact::Throttled(detail) => report(paused(Bucket::of_margin_calculator(), detail)),
        Exact::Unmeasured(detail) => report(Note::Execution(format!(
            "{} enters on its cached margin; the exact pre-trade figure is unmeasured: {detail}",
            order.proposal.identity.box_key
        ))),
        Exact::Measured(_) => {}
    }
    settle(order, &exact)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/exact.rs"]
mod tests;
