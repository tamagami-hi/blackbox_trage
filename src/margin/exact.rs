use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::Client;
use tokio::sync::mpsc;

use super::provider::{Asking, Holding, MarginKey, fetch};
use crate::dhan_api::dhan_oauth::cached_credentials;
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::dhan_api::pacing::{Bucket, Pacer, Priority};
use crate::execution::line::Ticketed;
use crate::execution::orders::{Command, EntryOrder, MarginHold, MarginRefusal};
use crate::execution::records::MarginBasis;
use crate::strategy::money::Money;

const EXACT_TIMEOUT: Duration = Duration::from_secs(3);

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

pub(crate) trait Measure {
    fn measure<'call>(&'call self, order: &'call EntryOrder) -> BoxFuture<'call, Exact>;
}

impl Measure for ExactStage {
    fn measure<'call>(&'call self, order: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        Box::pin(self.exact(order))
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
    stage: &impl Measure,
    report: impl Fn(String),
) {
    while let Some(Ticketed { ticket, command }) = inbound.recv().await {
        let command = match command {
            Command::Enter(order) => {
                let exact = stage.measure(&order).await;
                if let Exact::Unmeasured(detail) = &exact {
                    report(format!(
                        "{} enters on its cached margin; the exact pre-trade figure is unmeasured: \
                         {detail}",
                        order.proposal.identity.box_key
                    ));
                }
                settle(*order, &exact)
            }
            other => other,
        };
        if outbound.send(Ticketed { ticket, command }).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/margin/exact.rs"]
mod tests;
