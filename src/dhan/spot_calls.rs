use std::time::Duration;

use tokio::time::{Instant, MissedTickBehavior};

use super::dhan_rest_polls::last_prices;
use super::pacing::{Bucket, Pacer, Priority};
use crate::market_data::spots::SpotDesk;
use crate::server::state::now_millis;

pub(crate) struct SpotCall {
    pub(crate) client_id: String,
    pub(crate) access_token: String,
    pub(crate) pacer: Pacer,
    pub(crate) desk: SpotDesk,
}

pub(crate) async fn run(call: SpotCall, every: Duration, failed: impl Fn(String)) {
    let mut ticks = tokio::time::interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut failing = false;
    loop {
        ticks.tick().await;
        let Some(instruments) = call.desk.claim(Instant::now(), usize::MAX) else {
            continue;
        };
        if !call
            .pacer
            .permit_within(Bucket::Quote, Priority::Spare, every)
            .await
        {
            call.desk.release();
            continue;
        }
        match last_prices(&call.client_id, &call.access_token, &instruments).await {
            Ok(prices) => {
                call.desk
                    .absorb(&prices.units, Instant::now(), now_millis());
                failing = false;
            }
            Err(refusal) => {
                call.desk.release();
                if refusal.throttled() {
                    call.pacer.note_throttled(Bucket::Quote).await;
                }
                if !failing {
                    failed(format!(
                        "the selector's own spot call failed, so its spot prices age until a \
                         quote call carries them: {}",
                        refusal.into_detail()
                    ));
                }
                failing = true;
            }
        }
    }
}
