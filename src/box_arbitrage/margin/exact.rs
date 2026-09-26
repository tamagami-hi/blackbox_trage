use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::Client;
use tokio::sync::mpsc;

use super::confirm::{
    confirm_entry, confirm_exit, confirm_retry, confirm_unwind, refused, refused_exit,
};
use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::orders::{
    Command, EntryOrder, ExitOrder, MarginHold, MarginRefusal,
};
use crate::box_arbitrage::execution::records::MarginBasis;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Forced};
use crate::common::money::Money;
use crate::dhan::dhan_oauth::cached_credentials;
use crate::dhan::feed_packets::Depth;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::margin_calculator::{Asking, Holding, MarginKey, fetch};
use crate::dhan::pacing::{Bucket, Pacer, Priority};
use crate::dhan::quotes::{QuoteAsk, depths};

const EXACT_TIMEOUT: Duration = Duration::from_secs(3);
const QUOTE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Exact {
    Measured(Money),
    Unmeasured(String),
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
            Err(detail) => Exact::Unmeasured(detail),
        }
    }

    async fn quoted(&self, security_ids: [i32; BOX_LEGS]) -> Quoted {
        let Some(credentials) = cached_credentials().await else {
            return Quoted::Unquoted("no Dhan session is cached".to_owned());
        };
        if !self.pacer.permit(Bucket::Quote, Priority::Critical).await {
            return Quoted::Unquoted("the rate pacer is gone".to_owned());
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
            Err(detail) => return Quoted::Unquoted(detail),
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
            box_key: order.proposal.identity.box_key,
            exact: *amount,
            headroom,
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
    report: impl Fn(String),
) {
    forward(inbound, outbound, &stage, report).await;
}

pub(crate) async fn forward(
    mut inbound: mpsc::Receiver<Ticketed>,
    outbound: mpsc::Sender<Ticketed>,
    stage: &(impl Measure + Quote),
    report: impl Fn(String),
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
    report: &impl Fn(String),
) -> Command {
    match command {
        Command::Enter(order) => enter(*order, stage, report).await,
        Command::Retry(order) => match stage.quote(order.check.held.security_ids).await {
            Quoted::Depths(quoted) => {
                let decided = confirm_retry(*order, &quoted);
                if let Command::Rewind(intent) = &decided {
                    report(format!(
                        "{intent} rewinds instead of retrying: at Dhan's quote the retry no \
                         longer holds its share of the expected net"
                    ));
                }
                decided
            }
            Quoted::Unquoted(detail) => {
                report(format!(
                    "{} rewinds instead of retrying: Dhan's quote could not be read: {detail}",
                    order.intent
                ));
                Command::Rewind(Arc::clone(&order.intent))
            }
        },
        Command::Exit(order) => exit(*order, stage, report).await,
        Command::Unwind(order) => match stage.quote(order.legs.map(|leg| leg.security_id)).await {
            Quoted::Depths(quoted) => Command::Unwind(Box::new(confirm_unwind(*order, &quoted))),
            Quoted::Unquoted(detail) => {
                report(format!(
                    "{} unwinds on the feed's book: Dhan's quote could not be read: {detail}",
                    order.intent
                ));
                Command::Unwind(order)
            }
        },
        other => other,
    }
}

async fn exit(order: ExitOrder, stage: &impl Quote, report: &impl Fn(String)) -> Command {
    let confirmed = match stage.quote(order.security_ids).await {
        Quoted::Depths(quoted) => confirm_exit(order, &quoted),
        Quoted::Unquoted(detail) if order.basis.forced != Forced::No => {
            report(format!(
                "{} exits on the feed's book: Dhan's quote could not be read: {detail}",
                order.intent
            ));
            Ok(order)
        }
        Quoted::Unquoted(detail) => Err(refused_exit(
            &order,
            None,
            &format!("Dhan's quote could not be read: {detail}"),
        )),
    };
    match confirmed {
        Ok(order) => Command::Exit(Box::new(order)),
        Err(refusal) => {
            report(refusal.detail.clone());
            Command::QuoteRefused(refusal)
        }
    }
}

async fn enter(
    order: EntryOrder,
    stage: &(impl Measure + Quote),
    report: &impl Fn(String),
) -> Command {
    let confirmed = match stage.quote(order.proposal.identity.security_ids).await {
        Quoted::Depths(quoted) => confirm_entry(order, &quoted),
        Quoted::Unquoted(detail) => Err(refused(
            &order,
            None,
            &format!("Dhan's quote could not be read: {detail}"),
        )),
    };
    let order = match confirmed {
        Ok(order) => order,
        Err(refusal) => {
            report(refusal.detail.clone());
            return Command::QuoteRefused(refusal);
        }
    };
    let exact = stage.measure(&order).await;
    if let Exact::Unmeasured(detail) = &exact {
        report(format!(
            "{} enters on its cached margin; the exact pre-trade figure is unmeasured: {detail}",
            order.proposal.identity.box_key
        ));
    }
    settle(order, &exact)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/exact.rs"]
mod tests;
