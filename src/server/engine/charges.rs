use std::time::Duration;

use reqwest::Client;
use tokio::sync::watch;

use super::session::Session;
use crate::collector::charges::{self, ChargeCheck};
use crate::collector::records;
use crate::common::fees::RateCard;
use crate::dhan::dhan_oauth::cached_credentials;
use crate::dhan::pacing::{Bucket, Pacer};
use crate::dhan::trades;
use crate::market::clock;
use crate::server::state::{EngineState, now_millis};

const AFTER_THE_STOP_SECOND: i64 = 15 * 3600 + 31 * 60;
const LOOK_EVERY: Duration = Duration::from_secs(60);

pub(crate) fn due(
    second_of_day: i64,
    read_after_stop: bool,
    resolved: Option<usize>,
    seen: Option<usize>,
) -> bool {
    let box_closed = resolved.is_some() && seen.is_some() && resolved != seen;
    let after_stop = second_of_day >= AFTER_THE_STOP_SECOND && !read_after_stop;
    box_closed || after_stop
}

pub(crate) async fn run(
    engine: EngineState,
    mut sessions: watch::Receiver<Option<Session>>,
    pacer: Pacer,
) {
    let client = Client::new();
    let mut read_after_stop_for: Option<i64> = None;
    let mut seen: Option<usize> = None;
    let mut looks = tokio::time::interval(LOOK_EVERY);
    loop {
        let resolved = sessions
            .borrow()
            .as_ref()
            .map(|session| session.exposure.borrow().resolved);
        let now = clock::now_seconds();
        let today = clock::ist_day_number(now);
        if due(
            clock::second_of_ist_day(now),
            read_after_stop_for == Some(today),
            resolved,
            seen,
        ) {
            if clock::second_of_ist_day(now) >= AFTER_THE_STOP_SECOND {
                read_after_stop_for = Some(today);
            }
            check(&engine, &client, &pacer).await;
            keep(&engine).await;
        }
        seen = resolved;
        tokio::select! {
            _ = looks.tick() => {}
            changed = sessions.changed() => {
                if changed.is_err() {
                    return;
                }
                seen = None;
            }
        }
    }
}

async fn check(engine: &EngineState, client: &Client, pacer: &Pacer) {
    let Ok(day) = clock::ist_today() else {
        return;
    };
    let orders = match charges::day_orders(&day) {
        Ok(orders) => orders,
        Err(detail) => return engine.charges_failed(&day, detail),
    };
    if orders.is_empty() {
        return engine.publish_charges(ChargeCheck {
            day,
            checked_at_ms: now_millis(),
            ..ChargeCheck::default()
        });
    }
    let Some(card) = engine
        .active_profile()
        .await
        .map(|profile| RateCard::of(&profile.tariffs))
    else {
        return engine.charges_failed(
            &day,
            "no profile is applied, so there is no card to compare".to_owned(),
        );
    };
    let Some(credentials) = cached_credentials().await else {
        return engine.charges_failed(&day, "no Dhan session is cached".to_owned());
    };
    let credentials = (
        credentials.client_id.as_str(),
        credentials.access_token.as_str(),
    );
    match trades::fetch_day(client, credentials, &day, pacer).await {
        Ok(found) => {
            engine.publish_charges(charges::reconcile(
                &day,
                now_millis(),
                &orders,
                &found,
                &card,
            ));
        }
        Err(refusal) => {
            if refusal.throttled() {
                pacer.note_throttled(Bucket::NonTrading).await;
            }
            engine.charges_failed(&day, refusal.into_detail());
        }
    }
}

async fn keep(engine: &EngineState) {
    let Some(check) = engine.snapshot().charges.clone() else {
        return;
    };
    let path = records::charges_path(&check.day);
    let kept = async {
        let body = serde_json::to_vec(&check)?;
        if let Some(directory) = path.parent() {
            tokio::fs::create_dir_all(directory).await?;
        }
        tokio::fs::write(&path, body).await?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if let Err(error) = kept {
        eprintln!("the charge check could not be kept on disk: {error:#}");
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/charges.rs"]
mod tests;
