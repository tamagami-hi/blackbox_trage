use std::future::Future;
use std::time::Duration;

use tokio::time::{Instant, MissedTickBehavior};

use super::accounts::{Lane, Turn, next_turn};
use super::dhan_oauth::DhanCredentials;
use super::dhan_rest_polls::{Prices, last_prices};
use super::instruments::subscription::Subscription;
use super::pacing::{Pacer, Priority};
use super::rate_limit::Refusal;
use crate::market_data::spots::{Carrier, SpotDesk};
use crate::server::state::now_millis;

pub(crate) struct SpotCall {
    pub(crate) pacer: Pacer,
    pub(crate) desk: SpotDesk,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Tick {
    NotDue,
    NoPermit,
    CarriedMeanwhile,
    Fetched,
    Failed(Refusal),
}

pub(crate) async fn tick<Fetch, Fetched>(
    (desk, pacer): (&SpotDesk, &Pacer),
    every: Duration,
    turn: impl Future<Output = Option<Turn>>,
    fetch: Fetch,
) -> Tick
where
    Fetch: FnOnce(DhanCredentials, Vec<Subscription>) -> Fetched,
    Fetched: Future<Output = Result<Prices, Refusal>>,
{
    if desk.due(Instant::now(), Carrier::Selector) == 0 {
        return Tick::NotDue;
    }
    let Some(turn) = turn.await else {
        return Tick::NoPermit;
    };
    if !pacer
        .permit_within(turn.bucket, Priority::Spare, every)
        .await
    {
        return Tick::NoPermit;
    }
    let Some(instruments) = desk.claim(Instant::now(), usize::MAX, Carrier::Selector) else {
        return Tick::CarriedMeanwhile;
    };
    match fetch(turn.credentials, instruments).await {
        Ok(prices) => {
            desk.absorb(&prices.units, Instant::now(), now_millis());
            Tick::Fetched
        }
        Err(refusal) => {
            desk.release();
            if refusal.throttled() {
                pacer.note_throttled(turn.bucket).await;
            }
            Tick::Failed(refusal)
        }
    }
}

pub(crate) async fn run(call: SpotCall, every: Duration, failed: impl Fn(String)) {
    let mut ticks = tokio::time::interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut failing = false;
    loop {
        ticks.tick().await;
        let fetched = tick(
            (&call.desk, &call.pacer),
            every,
            next_turn(Lane::Quote),
            |credentials: DhanCredentials, instruments| async move {
                last_prices(
                    &credentials.client_id,
                    &credentials.access_token,
                    &instruments,
                )
                .await
            },
        )
        .await;
        match fetched {
            Tick::Fetched => failing = false,
            Tick::Failed(refusal) => {
                if !failing {
                    failed(format!(
                        "the selector's own spot call failed, so its spot prices age until a \
                         call carries them: {}",
                        refusal.into_detail()
                    ));
                }
                failing = true;
            }
            Tick::NotDue | Tick::NoPermit | Tick::CarriedMeanwhile => {}
        }
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/spot_calls.rs"]
mod tests;
