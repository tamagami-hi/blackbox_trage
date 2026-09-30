use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::Client;
use tokio::sync::mpsc;

use crate::box_arbitrage::execution::line::Ticketed;
use crate::box_arbitrage::execution::orders::{
    Command, EntryOrder, MarginHeld, MarginHold, MarginRefusal, QuoteRefusal,
};
use crate::box_arbitrage::execution::records::MarginBasis;
use crate::box_arbitrage::margin::FAILED_RETRY_MS;
use crate::box_arbitrage::margin::agreement::{Agreement, Compare};
use crate::box_arbitrage::margin::poll::{Legs, Track};
use crate::box_arbitrage::margin::table::BoxKey;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::money::Money;
use crate::dhan::dhan_oauth::cached_credentials;
use crate::dhan::feed_packets::Depth;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::subscription::Subscription;
use crate::dhan::margin_calculator::{Asking, Holding, MarginKey, fetch};
use crate::dhan::pacing::{self, Bucket, Pacer, Priority};
use crate::dhan::quotes::{QuoteAsk, Quotes, Unread, depths};
use crate::dhan::rate_limit::Refusal;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::market_data::spots::SpotDesk;
use crate::server::state::now_millis;

const EXACT_TIMEOUT: Duration = Duration::from_secs(3);
const EXACT_PERMIT_WAIT: Duration = Duration::from_secs(2);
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

pub(crate) fn unquoted_note(until_ms: Option<i64>, detail: &str) -> Note {
    match until_ms {
        Some(_) => paused(Bucket::Quote, detail),
        None => Note::Execution(format!("Dhan's quote could not be read: {detail}")),
    }
}

pub(crate) fn paused(bucket: Bucket, detail: &str) -> Note {
    Note::Problem(format!(
        "Dhan answered 429 on the {} category: no call is made there for {}s ({}); {detail}",
        bucket.label(),
        pacing::pause().as_secs(),
        pacing::pause_evidence()
    ))
}

pub(crate) type QuoteTimer = Arc<dyn Fn(u64, bool) + Send + Sync>;
pub(crate) type Latest = Arc<dyn Fn() -> Option<Arc<EvaluationSnapshot>> + Send + Sync>;
pub(crate) type Agreed = Arc<dyn Fn(&Agreement) + Send + Sync>;
pub(crate) type Riders = Arc<dyn Fn() -> Vec<Legs> + Send + Sync>;
pub(crate) type Tracked = Arc<dyn Fn(&BTreeMap<i32, Depth>, i64) + Send + Sync>;

pub(crate) struct ExactStage {
    pub(crate) client: Client,
    pub(crate) pacer: Pacer,
    pub(crate) segment: ExchangeSegment,
    pub(crate) timed: QuoteTimer,
    pub(crate) latest: Latest,
    pub(crate) agreed: Agreed,
    pub(crate) riders: Riders,
    pub(crate) tracked: Tracked,
    pub(crate) estimates: Estimates,
    pub(crate) gapped: Gapped,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Quoted {
    Depths(Box<[Depth; BOX_LEGS]>),
    Unquoted(String),
    Held { detail: String, until_ms: i64 },
}

pub(crate) fn held_books(detail: String) -> Books {
    Books::Held {
        detail,
        until_ms: held_until(),
    }
}

pub(crate) fn held_until() -> i64 {
    now_millis() + pause_millis()
}

pub(crate) fn pause_millis() -> i64 {
    pacing::pause().as_millis() as i64
}

fn unmeasured_refusal(order: &EntryOrder, held_ms: i64, detail: &str) -> Box<QuoteRefusal> {
    super::confirm::unmeasured(
        order,
        now_millis() + held_ms,
        &format!(
            "its exact margin could not be measured, so it is held back for {}s rather than sent \
             on Margin Sense's estimate: {detail}",
            held_ms / 1_000
        ),
    )
}

pub(crate) async fn measured_within(
    pacer: &Pacer,
    bucket: Bucket,
    call: impl Future<Output = Result<Money, Refusal>>,
) -> Exact {
    if !pacer
        .permit_within(bucket, Priority::Critical, EXACT_PERMIT_WAIT)
        .await
    {
        return Exact::Throttled(format!(
            "no margin permit came within {}s, so Dhan's rate limit is still in force",
            EXACT_PERMIT_WAIT.as_secs()
        ));
    }
    match call.await {
        Ok(total) => Exact::Measured(total),
        Err(refusal) if refusal.throttled() => {
            pacer.note_throttled(bucket).await;
            Exact::Throttled(refusal.into_detail())
        }
        Err(refusal) => Exact::Unmeasured(refusal.into_detail()),
    }
}

impl Quoted {
    pub(crate) fn unread(&self) -> Option<(&str, Option<i64>)> {
        match self {
            Self::Depths(_) => None,
            Self::Unquoted(detail) => Some((detail, None)),
            Self::Held { detail, until_ms } => Some((detail, Some(*until_ms))),
        }
    }
}

pub(crate) trait Measure {
    fn measure<'call>(&'call self, order: &'call EntryOrder) -> BoxFuture<'call, Exact>;

    fn estimate(&self, _key: &BoxKey) -> Option<(Money, i64)> {
        None
    }

    fn gapped(&self, _basis_points: i64) {}
}

pub(crate) type Estimates = Arc<dyn Fn(&BoxKey) -> Option<(Money, i64)> + Send + Sync>;
pub(crate) type Gapped = Arc<dyn Fn(i64) + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Books {
    Read(Quotes),
    Unquoted(String),
    Refused(String),
    Held { detail: String, until_ms: i64 },
}

pub(crate) trait Quote {
    fn quote_many<'call>(
        &'call self,
        security_ids: &'call [i32],
        spots: &'call [Subscription],
    ) -> BoxFuture<'call, Books>;
}

impl Measure for ExactStage {
    fn measure<'call>(&'call self, order: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        Box::pin(self.exact(order))
    }

    fn estimate(&self, key: &BoxKey) -> Option<(Money, i64)> {
        (self.estimates)(key)
    }

    fn gapped(&self, basis_points: i64) {
        (self.gapped)(basis_points);
    }
}

impl Quote for ExactStage {
    fn quote_many<'call>(
        &'call self,
        security_ids: &'call [i32],
        spots: &'call [Subscription],
    ) -> BoxFuture<'call, Books> {
        Box::pin(self.quoted(security_ids, spots))
    }
}

impl Compare for ExactStage {
    fn latest(&self) -> Option<Arc<EvaluationSnapshot>> {
        (self.latest)()
    }

    fn compared(&self, agreement: &Agreement) {
        (self.agreed)(agreement);
    }
}

impl Track for ExactStage {
    fn riders(&self) -> Vec<Legs> {
        (self.riders)()
    }

    fn tracked(&self, read: &BTreeMap<i32, Depth>, at_ms: i64) {
        (self.tracked)(read, at_ms);
    }
}

impl ExactStage {
    async fn exact(&self, order: &EntryOrder) -> Exact {
        let Some(credentials) = cached_credentials().await else {
            return Exact::Unmeasured("no Dhan session is cached".to_owned());
        };
        let asking = Asking {
            client: &self.client,
            client_id: &credentials.client_id,
            access_token: &credentials.access_token,
            segment: self.segment,
            holding: Holding::WithPositionsAndOrders,
            timeout: EXACT_TIMEOUT,
        };
        let key = key_of(order);
        measured_within(&self.pacer, Bucket::of_margin_calculator(), async move {
            fetch(&asking, &key).await
        })
        .await
    }

    async fn quoted(&self, security_ids: &[i32], spots: &[Subscription]) -> Books {
        let Some(credentials) = cached_credentials().await else {
            return Books::Unquoted("no Dhan session is cached".to_owned());
        };
        if !self
            .pacer
            .permit_within(Bucket::Quote, Priority::Critical, QUOTE_PERMIT_WAIT)
            .await
        {
            return held_books(format!(
                "no quote permit came within {}s, so Dhan's rate limit is still in force",
                QUOTE_PERMIT_WAIT.as_secs()
            ));
        }
        let ask = QuoteAsk {
            client: &self.client,
            client_id: &credentials.client_id,
            access_token: &credentials.access_token,
            timeout: QUOTE_TIMEOUT,
        };
        let asked = std::time::Instant::now();
        let answered = depths(&ask, security_ids, spots).await;
        (self.timed)(crate::market::clock::elapsed_us(asked), !spots.is_empty());
        if matches!(answered, Err(Unread::Throttled(_))) {
            self.pacer.note_throttled(Bucket::Quote).await;
        }
        books_of(answered)
    }
}

pub(crate) fn books_of(answered: Result<Quotes, Unread>) -> Books {
    match answered {
        Ok(found) => Books::Read(found),
        Err(Unread::Throttled(detail)) => held_books(detail),
        Err(Unread::NoAnswer(detail)) => Books::Unquoted(detail),
        Err(Unread::Refused(detail)) => Books::Refused(detail),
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

pub(crate) fn box_key_of(order: &EntryOrder) -> BoxKey {
    BoxKey {
        symbol: Arc::from(order.proposal.identity.symbol.as_str()),
        expiry: Arc::from(order.proposal.identity.expiry.as_str()),
        lower_strike_units: order.proposal.identity.lower_strike_units,
        upper_strike_units: order.proposal.identity.upper_strike_units,
        direction: order.proposal.direction,
        product: order.execution.product,
    }
}

pub(crate) fn settle(mut order: EntryOrder, exact: &Exact) -> Command {
    let amount = match exact {
        Exact::Measured(amount) => amount,
        Exact::Throttled(detail) => {
            return Command::QuoteRefused(unmeasured_refusal(&order, pause_millis(), detail));
        }
        Exact::Unmeasured(detail) => {
            return Command::QuoteRefused(unmeasured_refusal(&order, FAILED_RETRY_MS, detail));
        }
    };
    if let Some(headroom) = order.margin.headroom
        && *amount > headroom
    {
        return Command::MarginRefused(Box::new(MarginRefusal {
            box_key: order.proposal.identity.box_key.clone(),
            exact: *amount,
            headroom,
            held: MarginHeld {
                key: box_key_of(&order),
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
    lines: (mpsc::Receiver<Ticketed>, mpsc::Sender<Ticketed>),
    spots: SpotDesk,
    report: impl Fn(Note),
) {
    let (inbound, outbound) = lines;
    super::poll::forward(inbound, outbound, &stage, &spots, report).await;
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/exact.rs"]
mod tests;
