use std::time::Duration;

use super::*;
use crate::box_arbitrage::execution::orders::ResidualBox;
use crate::common::depth::Side;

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

async fn settles(waiting: &tokio::task::JoinHandle<()>) -> bool {
    for _ in 0..50 {
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(2)).await;
        if waiting.is_finished() {
            return true;
        }
    }
    false
}

#[tokio::test]
async fn a_switch_other_than_the_kill_switch_leaves_the_feed_up() {
    let engine = EngineState::new();
    let (_published, received) = watch::channel(exposure(false, false));
    let held = engine.clone();
    let waiting = tokio::spawn(async move { until_halt(&held, received).await });

    for switch in [
        Switch::TelegramUpdates,
        Switch::EngineAutoStart,
        Switch::BrokerAutomatedLogin,
        Switch::EngineRun,
    ] {
        engine.switch_in_memory(switch, !engine.switch_value(switch));
        assert!(
            !settles(&waiting).await,
            "toggling {} tore the feed down and restarted the login",
            switch.label()
        );
    }

    engine.switch_in_memory(Switch::Kill, true);
    assert!(
        settles(&waiting).await,
        "the kill switch must release the feed"
    );
}

#[tokio::test]
async fn a_kill_with_live_exposure_keeps_the_feed_until_the_book_is_flat() {
    let engine = EngineState::new();
    let (published, received) = watch::channel(exposure(true, true));
    let held = engine.clone();
    let waiting = tokio::spawn(async move { until_halt(&held, received).await });

    engine.switch_in_memory(Switch::Kill, true);
    assert!(
        !settles(&waiting).await,
        "a live box still needs prices to be closed"
    );

    published.send_replace(exposure(true, false));
    assert!(
        settles(&waiting).await,
        "the halt lands the moment nothing live is open"
    );
}

#[tokio::test]
async fn a_kill_with_only_paper_exposure_halts_at_once() {
    let engine = EngineState::new();
    let (_published, received) = watch::channel(exposure(false, true));
    let held = engine.clone();
    let waiting = tokio::spawn(async move { until_halt(&held, received).await });

    engine.switch_in_memory(Switch::Kill, true);
    assert!(settles(&waiting).await, "paper positions are not drained");
}
