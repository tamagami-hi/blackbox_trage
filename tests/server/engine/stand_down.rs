use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::box_arbitrage::execution::orders::{Exposure, ResidualBox};
use crate::common::depth::Side;
use crate::control::Switch;
use crate::dhan::pacing::{Bucket, Ceilings, Priority, run as run_scheduler};

const WAIT: Duration = Duration::from_millis(200);

fn exposure(live: bool, held: bool) -> Arc<Exposure> {
    let residual = held.then(|| ResidualBox {
        intent: Arc::from("box-1"),
        security_ids: [1, 2, 3, 4],
        opened_sides: [Side::Buy, Side::Sell, Side::Buy, Side::Sell],
        residual_units: [75, 0, 0, 0],
        requested: false,
    });
    Arc::new(Exposure {
        residual: residual.into_iter().collect(),
        live,
        ..Exposure::default()
    })
}

struct Bench {
    engine: EngineState,
    pacer: Pacer,
    exposure: watch::Sender<Arc<Exposure>>,
}

impl Bench {
    fn start(live: bool, held: bool) -> Self {
        let engine = EngineState::new();
        let (pacer, scheduler) =
            Pacer::new(Ceilings::documented().expect("the documented ceilings are consistent"));
        drop(tokio::spawn(run_scheduler(scheduler)));
        let (exposure, watched) = watch::channel(exposure(live, held));
        engine.publish_session(Some(Session::dhan("client", "token", watched)));
        drop(tokio::spawn(run(
            engine.clone(),
            engine.sessions(),
            pacer.clone(),
        )));
        Self {
            engine,
            pacer,
            exposure,
        }
    }

    fn kill(&self, engaged: bool) {
        self.engine.switch_in_memory(Switch::Kill, engaged);
        self.engine.publish_authority();
    }

    async fn served(&self, bucket: Bucket, priority: Priority) -> bool {
        self.pacer.permit_within(bucket, priority, WAIT).await
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(50)).await;
}

#[test]
fn the_stand_follows_the_kill_switch_and_whether_a_live_box_is_held() {
    assert_eq!(stand_of(false, false), Stand::Open);
    assert_eq!(stand_of(false, true), Stand::Open);
    assert_eq!(stand_of(true, true), Stand::Draining);
    assert_eq!(stand_of(true, false), Stand::Halted);
}

#[tokio::test(start_paused = true)]
async fn a_killed_engine_with_nothing_live_makes_no_call_to_dhan_of_any_kind() {
    let bench = Bench::start(false, false);
    settle().await;
    assert!(bench.served(Bucket::Order, Priority::Critical).await);

    bench.kill(true);
    settle().await;

    for (bucket, priority) in [
        (Bucket::Order, Priority::Critical),
        (Bucket::Quote, Priority::Critical),
        (Bucket::NonTrading, Priority::Critical),
        (Bucket::NonTrading, Priority::Background),
        (Bucket::Data, Priority::Critical),
        (Bucket::HelperNonTrading, Priority::Critical),
    ] {
        assert!(
            !bench.served(bucket, priority).await,
            "the {} bucket answered a {priority:?} call with the kill switch engaged and the book flat",
            bucket.label()
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_kill_over_a_live_box_leaves_the_orders_and_quotes_that_close_it_and_nothing_else() {
    let bench = Bench::start(true, true);
    settle().await;

    bench.kill(true);
    settle().await;

    assert!(bench.served(Bucket::Order, Priority::Critical).await);
    assert!(bench.served(Bucket::Quote, Priority::Critical).await);
    assert!(!bench.served(Bucket::NonTrading, Priority::Critical).await);
    assert!(!bench.served(Bucket::NonTrading, Priority::Background).await);
    assert!(!bench.served(Bucket::Quote, Priority::Spare).await);
    assert!(!bench.served(Bucket::HelperQuote, Priority::Critical).await);
}

#[tokio::test(start_paused = true)]
async fn a_drain_that_finishes_halts_the_pacer_without_another_switch_moving() {
    let bench = Bench::start(true, true);
    bench.kill(true);
    settle().await;
    assert!(bench.served(Bucket::Order, Priority::Critical).await);

    bench.exposure.send_replace(exposure(true, false));
    tokio::time::sleep(LOOK_EVERY * 2).await;

    assert!(
        !bench.served(Bucket::Order, Priority::Critical).await,
        "the book went flat and the pacer still let an order through"
    );
}

#[tokio::test(start_paused = true)]
async fn lifting_the_kill_switch_opens_the_pacer_again() {
    let bench = Bench::start(false, false);
    bench.kill(true);
    settle().await;
    assert!(!bench.served(Bucket::NonTrading, Priority::Background).await);

    bench.kill(false);
    settle().await;

    assert!(bench.served(Bucket::NonTrading, Priority::Background).await);
}
