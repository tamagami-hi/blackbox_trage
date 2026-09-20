use super::*;

#[test]
fn a_trading_day_converts_to_the_same_calendar_date() {
    let day = parse_day("2026-09-20").unwrap();
    assert_eq!(day.year(), 2026);
    assert_eq!(day.month(), time::Month::September);
    assert_eq!(day.day(), 20);
}

#[test]
fn a_malformed_trading_day_is_refused() {
    assert!(parse_day("not-a-day").is_err());
    assert!(parse_day("2026-02-30").is_err());
    assert!(parse_day("").is_err());
}

#[test]
fn a_leap_day_is_accepted_and_a_false_one_is_not() {
    assert!(parse_day("2024-02-29").is_ok());
    assert!(parse_day("2026-02-29").is_err());
}

#[test]
fn consecutive_days_are_exactly_one_day_apart() {
    let first = parse_day("2026-09-20").unwrap();
    let second = parse_day("2026-09-21").unwrap();
    assert_eq!(second.previous_day().unwrap(), first);
}

#[tokio::test]
async fn a_drain_writes_every_stage_and_every_measured_limit() {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("skipping: DATABASE_URL is not set");
        return;
    };
    if url.trim().is_empty() {
        eprintln!("skipping: DATABASE_URL is empty");
        return;
    }

    let database = Database::from_env();
    if database.ensure_schema().await.is_err() {
        eprintln!("skipping: Postgres is unreachable");
        return;
    }
    assert_eq!(
        database.health(),
        crate::storage::db::Health::Ready,
        "Ready must mean connected AND migrated, since that is what the drain needs"
    );

    let day = "2026-09-20";
    let pipeline = Pipeline::new();
    let limits =
        crate::metrics::limits::Limits::default().view(crate::market::clock::now_seconds());

    let drained = drain(&database, day, &pipeline, &limits).await.unwrap();
    assert_eq!(drained.stages, pipeline.stages.len());
    assert!(drained.limits > 0, "at least the consent row is measured");

    let again = drain(&database, day, &pipeline, &limits).await.unwrap();
    assert_eq!(
        again.stages, drained.stages,
        "draining the same day twice must upsert rather than fail"
    );

    let client = database.connect().await.unwrap();
    let stages: i64 = client
        .query_one(
            "SELECT count(*) FROM pipeline_run WHERE trading_day = $1",
            &[&parse_day(day).unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stages as usize, pipeline.stages.len());

    let unmeasured: i64 = client
        .query_one(
            "SELECT count(*) FROM limit_usage WHERE trading_day = $1 AND limit_key = $2",
            &[&parse_day(day).unwrap(), &"orders_per_second"],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        unmeasured, 0,
        "a not_built limit must not be written as a zero"
    );
}
