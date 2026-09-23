use super::*;

fn at(pipeline: &Pipeline, stage: Stage) -> &StageView {
    pipeline
        .stages
        .iter()
        .find(|entry| entry.id == stage)
        .expect("every Stage is listed in ORDER")
}

fn fresh() -> Pipeline {
    Pipeline::new()
}

#[test]
fn every_stage_appears_exactly_once_and_in_order() {
    let pipeline = fresh();
    assert_eq!(pipeline.stages.len(), ORDER.len());
    for (entry, expected) in pipeline.stages.iter().zip(ORDER.iter()) {
        assert_eq!(entry.id, *expected);
        assert_eq!(entry.label, expected.label());
    }
}

#[test]
fn reserved_stages_start_blocked_and_buildable_stages_start_idle() {
    let pipeline = fresh();
    for entry in &pipeline.stages {
        match entry.id {
            Stage::TradingEngine => {
                assert_eq!(entry.status, Status::Blocked, "{:?}", entry.id);
                assert!(!entry.detail.is_empty(), "{:?} must say why", entry.id);
            }
            _ => {
                assert_eq!(entry.status, Status::Idle, "{:?}", entry.id);
                assert!(entry.detail.is_empty(), "{:?}", entry.id);
            }
        }
    }
}

#[test]
fn a_run_records_a_duration_and_counts_one_attempt() {
    let mut pipeline = fresh();
    pipeline.begin(Stage::InstrumentDownload, 1_000);
    assert_eq!(
        pipeline.status_of(Stage::InstrumentDownload),
        Status::Running
    );
    pipeline.finish(Stage::InstrumentDownload, "ok".to_owned(), 1_250);

    let entry = at(&pipeline, Stage::InstrumentDownload);
    assert_eq!(entry.status, Status::Done);
    assert_eq!(entry.duration_ms, Some(250));
    assert_eq!(entry.attempts, 1);
    assert_eq!(entry.detail, "ok");
}

#[test]
fn a_failure_is_never_reported_as_done() {
    let mut pipeline = fresh();
    pipeline.begin(Stage::Authenticate, 500);
    pipeline.fail(Stage::Authenticate, "CONSENT_LIMIT_EXCEED".to_owned(), 900);

    assert_eq!(pipeline.status_of(Stage::Authenticate), Status::Failed);
    let entry = at(&pipeline, Stage::Authenticate);
    assert_eq!(entry.duration_ms, Some(400));
    assert!(entry.detail.contains("CONSENT_LIMIT_EXCEED"));
}

#[test]
fn retrying_a_stage_counts_attempts_and_clears_the_previous_outcome() {
    let mut pipeline = fresh();
    pipeline.begin(Stage::Authenticate, 0);
    pipeline.fail(Stage::Authenticate, "first".to_owned(), 100);
    pipeline.begin(Stage::Authenticate, 200);

    let entry = at(&pipeline, Stage::Authenticate);
    assert_eq!(entry.attempts, 2);
    assert_eq!(entry.status, Status::Running);
    assert_eq!(entry.finished_at_ms, None);
    assert_eq!(entry.duration_ms, None);
    assert!(entry.detail.is_empty());
}

#[test]
fn finishing_without_beginning_still_produces_a_usable_record() {
    let mut pipeline = fresh();
    pipeline.finish(Stage::TokenCache, "reused".to_owned(), 5_000);

    let entry = at(&pipeline, Stage::TokenCache);
    assert_eq!(entry.status, Status::Done);
    assert_eq!(entry.attempts, 1);
    assert_eq!(entry.duration_ms, Some(0));
}

#[test]
fn reset_clears_progress_but_reserved_stages_stay_blocked_with_their_reason() {
    let mut pipeline = fresh();
    pipeline.begin(Stage::Authenticate, 0);
    pipeline.finish(Stage::Authenticate, "done".to_owned(), 100);
    pipeline.block(Stage::AutoLogin, "automation off".to_owned());

    pipeline.reset();

    for entry in &pipeline.stages {
        assert_eq!(entry.started_at_ms, None, "{:?}", entry.id);
        assert_eq!(entry.finished_at_ms, None, "{:?}", entry.id);
        assert_eq!(entry.duration_ms, None, "{:?}", entry.id);
        assert_eq!(entry.attempts, 0, "{:?}", entry.id);
        match entry.id {
            Stage::TradingEngine => {
                assert_eq!(entry.status, Status::Blocked, "{:?}", entry.id);
                assert!(!entry.detail.is_empty(), "{:?}", entry.id);
            }
            _ => assert_eq!(entry.status, Status::Reset, "{:?}", entry.id),
        }
    }
}

#[test]
fn the_trading_engine_is_never_done_while_anything_upstream_is_not() {
    let pipeline = fresh();
    let upstream_all_done = pipeline
        .stages
        .iter()
        .take(ORDER.len() - 1)
        .all(|entry| entry.status == Status::Done);
    assert!(!upstream_all_done);
    assert_eq!(pipeline.status_of(Stage::TradingEngine), Status::Blocked);
}
