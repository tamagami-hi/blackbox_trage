use crate::pipeline::{Stage, Status};
use crate::server::state::EngineState;

fn token_fetch(engine: &EngineState) -> (Status, String) {
    let snapshot = engine.snapshot();
    let stage = snapshot
        .pipeline
        .stages
        .iter()
        .find(|stage| stage.id == Stage::TokenFetch)
        .expect("the token fetch is a stage");
    (stage.status, stage.detail.clone())
}

#[test]
fn a_bad_token_configuration_is_shown_on_the_pipeline_at_start() {
    let engine = EngineState::new();
    engine.report_token_configuration(vec![
        "Missing BROKER_LOGIN_CF_CLIENT_SECRET".to_owned(),
        "DHAN_TOKEN_API_SEED is not base32".to_owned(),
    ]);
    let (status, detail) = token_fetch(&engine);
    assert_eq!(status, Status::Failed);
    assert!(detail.contains("BROKER_LOGIN_CF_CLIENT_SECRET"), "{detail}");
    assert!(detail.contains("DHAN_TOKEN_API_SEED"), "{detail}");
}

#[test]
fn a_complete_token_configuration_leaves_the_pipeline_alone() {
    let engine = EngineState::new();
    engine.report_token_configuration(Vec::new());
    assert_eq!(token_fetch(&engine).0, Status::Idle);
}
