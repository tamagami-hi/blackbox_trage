use super::*;

#[test]
fn migration_ids_are_unique_and_ordered() {
    let ids: Vec<&str> = MIGRATIONS.iter().map(|(id, _)| *id).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "duplicate migration id");
    assert_eq!(sorted, ids, "migrations must be listed in applied order");
}

#[test]
fn every_migration_is_idempotent_and_non_empty() {
    for (id, sql) in MIGRATIONS {
        assert!(!sql.trim().is_empty(), "{id} is empty");
        let statements = sql.matches("CREATE TABLE").count();
        let guarded = sql.matches("CREATE TABLE IF NOT EXISTS").count();
        assert_eq!(
            statements, guarded,
            "{id} has a CREATE TABLE without IF NOT EXISTS, so re-running it would fail"
        );
        let indexes = sql.matches("CREATE INDEX").count();
        let guarded_indexes = sql.matches("CREATE INDEX IF NOT EXISTS").count();
        assert_eq!(
            indexes, guarded_indexes,
            "{id} has an unguarded CREATE INDEX"
        );
    }
}

#[test]
fn the_schema_defines_the_tables_the_plan_names() {
    let sql: String = MIGRATIONS.iter().map(|(_, sql)| *sql).collect();
    for table in [
        "pipeline_run",
        "limit_usage",
        "setting_change",
        "market_holiday",
        "execution_order",
    ] {
        assert!(
            sql.contains(&format!("CREATE TABLE IF NOT EXISTS {table}")),
            "{table} is missing from the schema"
        );
    }
}

#[test]
fn the_empty_tables_are_dropped_and_orders_are_keyed_by_their_attempt() {
    let (_, sql) = MIGRATIONS
        .iter()
        .find(|(id, _)| *id == "0003_attempts")
        .expect("0003 is listed");
    for table in ["box_fill", "box_order", "box_candidate", "pnl_day"] {
        assert!(
            sql.contains(&format!("DROP TABLE IF EXISTS {table};")),
            "{table} is dropped (REC-6)"
        );
    }
    assert!(
        sql.contains("ADD PRIMARY KEY (intent, phase, attempt, leg)"),
        "finished attempts keep their own rows (REC-5)"
    );
}

#[test]
fn the_records_migration_adds_the_four_tables_retention_names() {
    let (_, sql) = MIGRATIONS
        .iter()
        .find(|(id, _)| *id == "0004_records")
        .expect("0004 is listed");
    for table in [
        "box_figures",
        "broker_message",
        "charge_check",
        "activity_record",
    ] {
        assert!(
            sql.contains(&format!("CREATE TABLE IF NOT EXISTS {table} (")),
            "{table} is created (REC-8)"
        );
    }
}

#[test]
fn an_absent_database_url_reports_disabled_rather_than_unreachable() {
    let health = Health::from_code(Health::Disabled.code());
    assert_eq!(health, Health::Disabled);
    assert_eq!(Health::Disabled.label(), "not configured");
    assert_eq!(Health::Unreachable.label(), "unreachable");
    assert_eq!(Health::Ready.label(), "ready");
}

#[test]
fn health_codes_round_trip() {
    for health in [Health::Disabled, Health::Unreachable, Health::Ready] {
        assert_eq!(Health::from_code(health.code()), health);
    }
    assert_eq!(Health::from_code(200), Health::Disabled);
}

#[tokio::test]
async fn connecting_without_a_url_fails_with_a_reason_rather_than_hanging() {
    let database = Database {
        url: None,
        health: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(Health::Disabled.code())),
        migrated: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let error = database.connect().await.err().unwrap();
    assert!(format!("{error:#}").contains("DATABASE_URL"));
    assert_eq!(database.health(), Health::Disabled);
}

#[tokio::test]
async fn an_unreachable_database_is_marked_unreachable_and_does_not_panic() {
    let database = Database {
        url: Some("postgres://nobody@127.0.0.1:1/absent".to_owned()),
        health: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(Health::Unreachable.code())),
        migrated: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    assert!(database.connect().await.is_err());
    assert_eq!(database.health(), Health::Unreachable);
}

#[tokio::test]
async fn an_unconfigured_database_treats_schema_setup_as_a_no_op() {
    let database = Database {
        url: None,
        health: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(Health::Disabled.code())),
        migrated: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    assert_eq!(database.ensure_schema().await.unwrap(), 0);
    assert_eq!(
        database.health(),
        Health::Disabled,
        "an absent DATABASE_URL is a choice and must not read as a fault"
    );
    assert!(!database.configured());
}

#[tokio::test]
async fn schema_setup_stays_retryable_after_it_fails() {
    let database = Database {
        url: Some("postgres://nobody@127.0.0.1:1/absent".to_owned()),
        health: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(Health::Unreachable.code())),
        migrated: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };

    for attempt in 1..=3 {
        assert!(
            database.ensure_schema().await.is_err(),
            "attempt {attempt} should report the failure rather than swallow it"
        );
        assert_eq!(database.health(), Health::Unreachable);
    }

    assert!(
        !database.migrated.load(std::sync::atomic::Ordering::Relaxed),
        "a failed attempt must not latch as migrated, or the engine would \
         stop retrying and the end-of-day drain would fail every day"
    );
}
