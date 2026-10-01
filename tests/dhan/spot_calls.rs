use super::*;

use std::collections::BTreeMap;

use crate::dhan::instruments::segments::ExchangeSegment;

const EVERY: Duration = Duration::from_secs(5);

fn must_not_fetch(
    _: DhanCredentials,
    _: Vec<Subscription>,
) -> std::future::Ready<Result<Prices, Refusal>> {
    panic!("nothing may be fetched here")
}

async fn trading(pacer: Pacer) -> Result<Turn, Missed> {
    if !pacer
        .permit_within(crate::dhan::pacing::Bucket::Quote, Priority::Spare, EVERY)
        .await
    {
        return Err(Missed::NoPermit);
    }
    Ok(Turn {
        account: crate::dhan::dhan_oauth::Account::Trading,
        credentials: DhanCredentials {
            client_id: "100001".to_owned(),
            access_token: "token".to_owned(),
        },
        bucket: crate::dhan::pacing::Bucket::Quote,
    })
}

fn the_days_spots() -> Vec<Subscription> {
    (1..=218)
        .map(|id| Subscription {
            segment: ExchangeSegment::NseEq,
            security_id: id.to_string(),
        })
        .collect()
}

fn due_desk() -> SpotDesk {
    let desk = SpotDesk::default();
    desk.carry(the_days_spots());
    desk.every(EVERY);
    desk
}

#[tokio::test(start_paused = true)]
async fn the_selectors_call_sends_nothing_when_a_quote_carried_the_spots_while_it_waited() {
    let desk = due_desk();
    let pacer = crate::dhan::fixtures::idle();
    assert!(
        pacer
            .permit(crate::dhan::pacing::Bucket::Quote, Priority::Critical)
            .await,
        "a confirmation holds the quote window"
    );

    let waiting = tokio::spawn({
        let desk = desk.clone();
        let pacer = pacer.clone();
        async move { tick((&desk, &pacer), trading(pacer.clone()), must_not_fetch).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;

    let riding = desk
        .claim(Instant::now(), 218, Carrier::Quote)
        .expect("while the selector's call waits for its permit, a quote may still carry them");
    let answer: BTreeMap<Subscription, i64> = riding
        .iter()
        .map(|spot| (spot.clone(), 1_400_000_000))
        .collect();
    desk.absorb(&answer, Instant::now(), now_millis());

    assert_eq!(
        waiting.await.expect("the tick finishes"),
        Tick::CarriedMeanwhile,
        "the selector's call claims only once its permit arrives, finds them carried, and sends \
         nothing"
    );
}

#[tokio::test(start_paused = true)]
async fn the_selectors_call_fetches_the_spots_when_nothing_carried_them() {
    let desk = due_desk();
    let pacer = crate::dhan::fixtures::idle();

    let fetched = tick(
        (&desk, &pacer),
        trading(pacer.clone()),
        |_, instruments| async move {
            Ok(Prices {
                units: instruments
                    .iter()
                    .map(|spot| (spot.clone(), 1_400_000_000))
                    .collect(),
                requested: instruments.len(),
                missing: Vec::new(),
            })
        },
    )
    .await;

    assert_eq!(fetched, Tick::Fetched);
    assert_eq!(desk.latest().priced(), 218);
    assert_eq!(
        tick((&desk, &pacer), trading(pacer.clone()), must_not_fetch).await,
        Tick::NotDue
    );
}
