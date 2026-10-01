use std::sync::Arc;

use reqwest::Client;
use tokio::sync::watch;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Mode;
use crate::common::money::Money;
use crate::dhan::funds::{Funds, fetch};
use crate::dhan::pacing::{Bucket, Pacer};
use crate::server::state::now_millis;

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
            Mode::Live => "live: rebased on the broker's /fundlimit after every terminal box",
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

pub(crate) struct FundReader {
    pub(crate) client: Client,
    pub(crate) client_id: String,
    pub(crate) access_token: String,
    pub(crate) pacer: Pacer,
}

pub(crate) async fn run(
    reader: FundReader,
    mut exposure: watch::Receiver<Arc<Exposure>>,
    published: watch::Sender<Arc<FundState>>,
    observe: impl Fn(&FundState, Mode),
) {
    let mut reconciled_for: Option<usize> = None;
    let mut shown: Option<Mode> = None;
    loop {
        let (resolved, held, mode) = {
            let seen = exposure.borrow_and_update();
            (seen.resolved, seen.live_held, seen.mode)
        };
        if reconciled_for != Some(resolved) {
            reconciled_for = Some(resolved);
            let before = Arc::clone(&published.borrow());
            let after = match fetch(
                &reader.client,
                &reader.client_id,
                &reader.access_token,
                &reader.pacer,
            )
            .await
            {
                Ok(funds) => before.reconciled(funds, held),
                Err(refusal) => {
                    if refusal.throttled() {
                        reader.pacer.note_throttled(Bucket::NonTrading).await;
                    }
                    before.failed(refusal.into_detail())
                }
            };
            observe(&after, mode);
            shown = Some(mode);
            published.send_replace(Arc::new(after));
        } else if shown != Some(mode) {
            observe(&published.borrow(), mode);
            shown = Some(mode);
        }
        if exposure.changed().await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/funds.rs"]
mod tests;
