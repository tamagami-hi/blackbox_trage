use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::Client;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Mode;
use crate::common::money::Money;
use crate::dhan::funds::{Funds, fetch};
use crate::dhan::pacing::{Bucket, Pacer};
use crate::dhan::rate_limit::Refusal;
use crate::server::state::now_millis;

const RETRY_AFTER: Duration = Duration::from_secs(5);
const REFRESH_EVERY: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct FundState {
    pub(crate) funds: Option<Funds>,
    pub(crate) held_at_reconciliation: Option<Money>,
    pub(crate) reconciled_at_ms: Option<i64>,
    pub(crate) failure: Option<String>,
    pub(crate) reads: u64,
}

impl FundState {
    pub(crate) fn account_available(&self, mode: Mode) -> Option<Money> {
        match mode {
            Mode::Paper => None,
            Mode::Live => self.funds?.available.add(self.held_at_reconciliation?),
        }
    }

    pub(crate) fn broker_available(&self) -> Option<Money> {
        Some(self.funds?.available)
    }

    pub(crate) const fn source(mode: Mode) -> &'static str {
        match mode {
            Mode::Paper => {
                "paper: the entered budget decides, or with the account margin chosen the broker's \
                 /fundlimit figure plus today's paper result"
            }
            Mode::Live => {
                "live: rebased on the broker's /fundlimit every minute and after every box opens or \
                 finishes, read once no live box is mid-way"
            }
        }
    }

    fn reconciled(&self, funds: Funds, held: Option<Money>) -> Self {
        Self {
            funds: Some(funds),
            held_at_reconciliation: held,
            reconciled_at_ms: Some(now_millis()),
            failure: None,
            reads: self.reads + 1,
        }
    }

    fn failed(&self, detail: String) -> Self {
        Self {
            failure: Some(detail),
            reads: self.reads + 1,
            ..self.clone()
        }
    }
}

pub(crate) trait ReadFunds {
    fn read(&self) -> BoxFuture<'_, Result<Funds, Refusal>>;
}

pub(crate) struct FundReader {
    pub(crate) client: Client,
    pub(crate) client_id: String,
    pub(crate) access_token: String,
    pub(crate) pacer: Pacer,
}

impl ReadFunds for FundReader {
    fn read(&self) -> BoxFuture<'_, Result<Funds, Refusal>> {
        Box::pin(async move {
            let read = fetch(
                &self.client,
                &self.client_id,
                &self.access_token,
                &self.pacer,
            )
            .await;
            if let Err(refusal) = &read
                && refusal.throttled()
            {
                self.pacer.note_throttled(Bucket::NonTrading).await;
            }
            read
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Standing {
    resolved: usize,
    live_held: Option<Money>,
    live_mid_way: bool,
    matched_updates: u64,
}

impl Standing {
    fn of(exposure: &Exposure) -> Self {
        Self {
            resolved: exposure.resolved,
            live_held: exposure.live_held,
            live_mid_way: exposure.live_mid_way,
            matched_updates: exposure.matched_updates,
        }
    }
}

pub(crate) async fn run(
    reader: impl ReadFunds,
    mut exposure: watch::Receiver<Arc<Exposure>>,
    published: watch::Sender<Arc<FundState>>,
    observe: impl Fn(&FundState, Mode),
) {
    let mut landed: Option<(Instant, Standing)> = None;
    let mut retry_at: Option<Instant> = None;
    let mut shown: Option<Mode> = None;
    loop {
        let (standing, mode) = {
            let seen = exposure.borrow_and_update();
            (Standing::of(&seen), seen.mode)
        };
        let now = Instant::now();
        let fresh_until = landed
            .filter(|(_, read)| *read == standing)
            .map(|(at, _)| at + REFRESH_EVERY)
            .filter(|until| now < *until);
        let held_off = retry_at.filter(|at| now < *at);
        let settled = !standing.live_mid_way;
        if settled && fresh_until.is_none() && held_off.is_none() {
            let read = reader.read().await;
            let moved = Standing::of(&exposure.borrow()) != standing;
            let before = Arc::clone(&published.borrow());
            let after = match read {
                Ok(_) if moved => continue,
                Ok(funds) => {
                    landed = Some((Instant::now(), standing));
                    retry_at = None;
                    before.reconciled(funds, standing.live_held)
                }
                Err(refusal) => {
                    retry_at = Some(Instant::now() + RETRY_AFTER);
                    before.failed(refusal.into_detail())
                }
            };
            observe(&after, mode);
            shown = Some(mode);
            published.send_replace(Arc::new(after));
            continue;
        }
        if shown != Some(mode) {
            observe(&published.borrow(), mode);
            shown = Some(mode);
        }
        let wake_at = if settled {
            held_off.or(fresh_until)
        } else {
            None
        };
        let woke = match wake_at {
            Some(at) => tokio::select! {
                changed = exposure.changed() => changed.is_ok(),
                () = tokio::time::sleep_until(at) => true,
            },
            None => exposure.changed().await.is_ok(),
        };
        if !woke {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/funds.rs"]
mod tests;
