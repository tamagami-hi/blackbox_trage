use reqwest::Client;
use tokio::sync::mpsc;

use super::cache::{Estimate, MarginKey, Source};
use super::provider::fetch;
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::dhan_api::pacing::{Bucket, Pacer, Priority};
use crate::market::clock::elapsed_us;
use crate::server::state::now_millis;

pub(crate) const HINT_CAPACITY: usize = 64;
pub(crate) const ESTIMATE_CAPACITY: usize = 64;

#[derive(Debug)]
pub(crate) struct Channels {
    pub(crate) hints: mpsc::Sender<MarginKey>,
    pub(crate) estimates: mpsc::Receiver<(MarginKey, Estimate)>,
}

#[derive(Debug)]
pub(crate) struct Worker {
    pub(crate) hints: mpsc::Receiver<MarginKey>,
    pub(crate) estimates: mpsc::Sender<(MarginKey, Estimate)>,
}

pub(crate) fn pair() -> (Channels, Worker) {
    let (hint_tx, hint_rx) = mpsc::channel(HINT_CAPACITY);
    let (estimate_tx, estimate_rx) = mpsc::channel(ESTIMATE_CAPACITY);
    (
        Channels {
            hints: hint_tx,
            estimates: estimate_rx,
        },
        Worker {
            hints: hint_rx,
            estimates: estimate_tx,
        },
    )
}

pub(crate) async fn run(
    client: Client,
    client_id: String,
    access_token: String,
    segment: ExchangeSegment,
    mut worker: Worker,
    pacer: Pacer,
    mut measured: impl FnMut(u64),
) {
    while let Some(key) = worker.hints.recv().await {
        if !pacer
            .permit(Bucket::of_margin_calculator(), Priority::Background)
            .await
        {
            return;
        }
        let asked = std::time::Instant::now();
        let fetched = fetch(&client, &client_id, &access_token, &key, segment).await;
        measured(elapsed_us(asked));
        let estimate = match fetched {
            Ok(required) => Estimate::Known {
                required,
                observed_at_ms: now_millis(),
                source: Source::DhanMulti,
            },
            Err(detail) => Estimate::Unknown {
                attempted_at_ms: now_millis(),
                detail,
            },
        };
        if worker.estimates.send((key, estimate)).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/margin/sense.rs"]
mod tests;
