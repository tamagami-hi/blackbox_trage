use super::*;

fn idle_pacer() -> crate::dhan_api::pacing::Pacer {
    let ceilings =
        crate::dhan_api::pacing::Ceilings::documented().expect("the documented ceilings hold");
    let (pacer, scheduler) = crate::dhan_api::pacing::Pacer::new(ceilings);
    drop(tokio::spawn(crate::dhan_api::pacing::run(scheduler)));
    pacer
}

use crate::margin::cache::{MarginCache, Product};
use crate::strategy::box_math::Direction;
use crate::strategy::money::Money;

fn key() -> MarginKey {
    MarginKey {
        contract_ids: [11, 22, 33, 44],
        direction: Direction::Long,
        quantity: 50,
        product: Product::Margin,
        limit_units: [100, 200, 300, 400],
        universe_version: 1,
    }
}

#[tokio::test]
async fn a_hint_crosses_to_the_worker_and_an_estimate_crosses_back() {
    let (mut channels, mut worker) = pair();

    channels.hints.send(key()).await.expect("the hint is taken");
    let received = worker.hints.recv().await.expect("the worker sees it");
    assert_eq!(received, key());

    worker
        .estimates
        .send((
            key(),
            Estimate::Known {
                required: Money::from_rupees(40_000),
                observed_at_ms: 1,
                source: Source::DhanMulti,
            },
        ))
        .await
        .expect("the estimate is taken");

    let (back, estimate) = channels.estimates.recv().await.expect("it arrives");
    assert_eq!(back, key());

    let mut cache = MarginCache::default();
    cache.record(back, estimate);
    assert_eq!(cache.stats().known, 1);
}

#[tokio::test]
async fn the_hint_channel_is_bounded_so_a_busy_pass_cannot_grow_it_without_limit() {
    let (channels, _worker) = pair();

    let mut accepted = 0;
    for _ in 0..HINT_CAPACITY * 2 {
        if channels.hints.try_send(key()).is_ok() {
            accepted += 1;
        }
    }

    assert_eq!(
        accepted, HINT_CAPACITY,
        "the channel refuses beyond its bound rather than queueing every candidate"
    );
}

#[tokio::test]
async fn the_worker_stops_when_the_watcher_goes_away() {
    let (channels, worker) = pair();
    drop(channels);

    let ended = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        run(
            reqwest::Client::new(),
            "CLIENT1".to_owned(),
            "token".to_owned(),
            crate::dhan_api::instruments::segments::ExchangeSegment::NseFno,
            worker,
            idle_pacer(),
        ),
    )
    .await;

    assert!(
        ended.is_ok(),
        "a closed hint channel must end margin sense rather than leaving a task alive"
    );
}
