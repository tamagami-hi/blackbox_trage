use super::*;

use crate::control::fixtures::sane;
use crate::control::profiles::Band;

const NOW: i64 = 1_700_000_000_000;

#[test]
fn saving_persists_a_revision_and_activates_nothing() {
    let mut profiles = Profiles::default();

    let revision = profiles
        .save("intraday", sane(), NOW)
        .expect("it validates");

    assert_eq!(revision, 1);
    assert_eq!(
        profiles.latest("intraday").map(|latest| latest.revision),
        Some(1)
    );
    assert_eq!(
        profiles.active, None,
        "saving must never activate, or the operator cannot stage a change"
    );
    assert_eq!(profiles.active_profile(), None);
}

#[test]
fn revisions_are_immutable_and_numbered_in_order() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");

    let mut changed = sane();
    changed.selector.band = Band::Three;
    let second = profiles.save("intraday", changed, NOW + 1).expect("saves");

    assert_eq!(second, 2);
    let history = &profiles.saved["intraday"];
    assert_eq!(history.len(), 2);
    assert_eq!(
        history[0].profile.selector.band,
        Band::Two,
        "an earlier revision cannot be rewritten by a later save"
    );
    assert_eq!(history[1].profile.selector.band, Band::Three);
}

#[test]
fn an_invalid_profile_is_refused_before_it_is_stored() {
    let mut profiles = Profiles::default();
    let mut broken = sane();
    broken.watcher.long_boxes = false;
    broken.watcher.short_boxes = false;

    let refused = profiles.save("intraday", broken, NOW).expect_err("refused");

    assert!(refused.detail().contains("long_boxes"));
    assert!(profiles.saved.is_empty(), "nothing is stored on refusal");
}

#[test]
fn applying_needs_the_expected_active_revision_and_reports_a_conflict() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");

    let conflict = profiles
        .apply("intraday", 1, Some(7), NOW)
        .expect_err("the expectation is wrong");
    assert_eq!(
        conflict,
        Refused::RevisionConflict {
            expected: Some(7),
            actual: None
        }
    );
    assert_eq!(profiles.active, None);

    profiles
        .apply("intraday", 1, None, NOW)
        .expect("the first apply expects no active revision");
    assert_eq!(profiles.active.map(|active| active.revision), Some(1));
}

#[test]
fn applying_a_second_revision_must_name_the_one_it_replaces() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    let mut changed = sane();
    changed.watcher.heartbeat_ms = 75;
    profiles.save("intraday", changed, NOW).expect("saves");
    profiles.apply("intraday", 1, None, NOW).expect("applies");

    let stale = profiles
        .apply("intraday", 2, None, NOW)
        .expect_err("a stale expectation is a conflict, not a last write wins");
    assert!(stale.detail().contains("active revision is 1"));

    let applied = profiles
        .apply("intraday", 2, Some(1), NOW)
        .expect("the correct expectation applies");
    assert_eq!(applied.watcher.heartbeat_ms, 75);
    assert_eq!(profiles.active_profile(), Some(applied));
}

#[test]
fn an_unknown_profile_or_revision_is_named_in_the_refusal() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");

    assert_eq!(
        profiles.apply("swing", 1, None, NOW),
        Err(Refused::UnknownProfile("swing".to_owned()))
    );
    assert_eq!(
        profiles.apply("intraday", 9, None, NOW),
        Err(Refused::UnknownRevision {
            name: "intraday".to_owned(),
            revision: 9
        })
    );
}

#[test]
fn reset_reads_the_latest_saved_revision_not_the_active_one() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    profiles.apply("intraday", 1, None, NOW).expect("applies");

    let mut changed = sane();
    changed.selector.band = Band::One;
    profiles.save("intraday", changed, NOW).expect("saves");

    assert_eq!(
        profiles.latest("intraday").map(|latest| latest.revision),
        Some(2)
    );
    assert_eq!(
        profiles
            .latest("intraday")
            .map(|latest| latest.profile.selector.band),
        Some(Band::One),
        "reset restores the last saved values, which may be ahead of the active revision"
    );
    assert_eq!(
        profiles.active_profile().map(|active| active.selector.band),
        Some(Band::Two),
        "the active revision is untouched by a later save"
    );
}

#[test]
fn a_store_round_trips_through_its_file() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("profiles.json");

    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    profiles.apply("intraday", 1, None, NOW).expect("applies");
    store(&path, &profiles).expect("writes");

    let reloaded = load(&path);
    assert_eq!(reloaded.names(), vec!["intraday".to_owned()]);
    assert_eq!(reloaded.active.map(|active| active.revision), Some(1));
    assert_eq!(reloaded.active_profile(), Some(sane()));
}

#[test]
fn an_absent_or_corrupt_file_loads_as_empty_rather_than_failing_startup() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let missing = directory.path().join("absent.json");
    assert!(load(&missing).saved.is_empty());

    let corrupt = directory.path().join("corrupt.json");
    std::fs::write(&corrupt, "{ not json").expect("writes");
    assert!(load(&corrupt).saved.is_empty());
}

#[test]
fn saved_profiles_live_inside_the_data_directory_the_container_keeps() {
    let relative = path()
        .strip_prefix(crate::config::data_path(""))
        .expect("the path resolves against BLACKBOX_HOME")
        .to_path_buf();

    assert_eq!(
        relative,
        std::path::PathBuf::from("data/profiles.json"),
        "only data/ is a volume; a file beside it is lost when the container is recreated"
    );
}

#[test]
fn a_legacy_file_is_carried_into_data_whole_and_removed() {
    let home = tempfile::tempdir().expect("a temporary directory");
    let legacy = home.path().join("profiles.json");
    let current = home.path().join("data").join("profiles.json");
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    profiles.apply("intraday", 1, None, NOW).expect("applies");
    store(&legacy, &profiles).expect("writes");

    assert_eq!(
        carry_legacy(&legacy, &current).expect("moves"),
        Carried::Moved
    );

    assert!(!legacy.exists(), "a carried file must not be read twice");
    let reloaded = load(&current);
    assert_eq!(reloaded.active.map(|active| active.revision), Some(1));
    assert_eq!(reloaded.active_profile(), Some(sane()));
}

#[test]
fn a_legacy_file_never_overwrites_the_profiles_already_in_data() {
    let home = tempfile::tempdir().expect("a temporary directory");
    let legacy = home.path().join("profiles.json");
    let current = home.path().join("data").join("profiles.json");
    let mut older = Profiles::default();
    older.save("stale", sane(), NOW).expect("saves");
    store(&legacy, &older).expect("writes");
    let mut newer = Profiles::default();
    newer.save("intraday", sane(), NOW).expect("saves");
    store(&current, &newer).expect("writes");

    assert_eq!(
        carry_legacy(&legacy, &current).expect("decides"),
        Carried::LeftBeside
    );

    assert_eq!(load(&current).names(), vec!["intraday".to_owned()]);
    assert!(
        legacy.exists(),
        "the operator decides what to do with the old file"
    );
}

#[test]
fn nothing_is_carried_when_there_is_no_legacy_file() {
    let home = tempfile::tempdir().expect("a temporary directory");
    let legacy = home.path().join("profiles.json");
    let current = home.path().join("data").join("profiles.json");

    assert_eq!(
        carry_legacy(&legacy, &current).expect("decides"),
        Carried::Nothing
    );
    assert!(!current.exists());
}

fn stored_with_active_tariff(path: &std::path::Path, from: &str, to: &str) {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    profiles.apply("intraday", 1, None, NOW).expect("applies");
    store(path, &profiles).expect("writes");
    let edited = std::fs::read_to_string(path)
        .expect("reads")
        .replace(from, to);
    std::fs::write(path, edited).expect("writes");
}

#[test]
fn an_active_profile_that_fails_validation_on_load_is_not_applied() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("profiles.json");
    stored_with_active_tariff(&path, "\"buy_stamp_duty\": 3000", "\"buy_stamp_duty\": -1");

    let mut loaded = load(&path);
    let refusal = loaded
        .refuse_invalid_active()
        .expect("a hand-edited negative rate must not be applied");

    assert!(refusal.contains("buy_stamp_duty"), "{refusal}");
    assert_eq!(loaded.active_profile(), None);
    assert_eq!(loaded.active_revision(), None);
    assert_eq!(
        loaded.names(),
        vec!["intraday".to_owned()],
        "the saved revisions are kept for the operator to correct"
    );
    let view = crate::server::state::ProfilesView::of(&loaded);
    assert!(view.tariffs.is_none());
}

#[test]
fn a_valid_active_profile_is_left_applied_on_load() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("profiles.json");
    stored_with_active_tariff(&path, "unchanged", "unchanged");

    let mut loaded = load(&path);

    assert_eq!(loaded.refuse_invalid_active(), None);
    assert_eq!(loaded.active_profile(), Some(sane()));
}

#[test]
fn applying_a_stored_revision_that_fails_validation_is_refused_unchanged() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    profiles.saved.get_mut("intraday").expect("saved")[0]
        .profile
        .tariffs
        .buy_stamp_duty = -1;

    let refused = profiles.apply("intraday", 1, None, NOW);

    assert!(matches!(refused, Err(Refused::Invalid(_))));
    assert_eq!(profiles.active, None, "a refused apply must not activate");
    assert_eq!(profiles.active_name, None);
}

#[test]
fn the_budget_baseline_survives_an_apply_that_keeps_the_entered_budget() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).expect("saves");
    let mut gate = sane();
    gate.watcher.entry_gate_paise += 10_000;
    profiles.save("intraday", gate, NOW).expect("saves");
    let mut budget = sane();
    budget.margin.entered_budget_paise += 5_000_000;
    profiles.save("intraday", budget, NOW).expect("saves");

    profiles.apply("intraday", 1, None, NOW).expect("applies");
    assert_eq!(profiles.budget_since_ms(), Some(NOW));

    profiles
        .apply("intraday", 2, Some(1), NOW + 60_000)
        .expect("applies");
    assert_eq!(
        profiles.budget_since_ms(),
        Some(NOW),
        "a new entry gate is not a new budget, so profit realised since keeps counting"
    );

    profiles
        .apply("intraday", 3, Some(2), NOW + 120_000)
        .expect("applies");
    assert_eq!(
        profiles.budget_since_ms(),
        Some(NOW + 120_000),
        "entering a new budget starts the count again"
    );
}

#[test]
fn a_file_written_before_the_baseline_existed_counts_from_its_apply() {
    let stored =
        r#"{"saved":{},"active_name":null,"active":{"revision":4,"applied_at_ms":1700000000000}}"#;
    let profiles: Profiles = serde_json::from_str(stored).expect("an older file reads");
    assert_eq!(profiles.budget_since_ms(), Some(1_700_000_000_000));
}

#[test]
fn the_last_used_profile_is_the_active_one_whenever_one_is_active() {
    let mut profiles = Profiles::default();
    profiles.save("intraday", sane(), NOW).unwrap();
    profiles.save("cautious", sane(), NOW + 1_000).unwrap();
    profiles.apply("intraday", 1, None, NOW + 2_000).unwrap();
    assert_eq!(
        profiles.last_used(),
        Some("intraday".to_owned()),
        "the profile in force wins over one saved more recently"
    );
}

#[test]
fn with_nothing_active_the_most_recently_saved_profile_is_the_last_used() {
    let mut profiles = Profiles::default();
    assert_eq!(profiles.last_used(), None);
    profiles.save("intraday", sane(), NOW + 5_000).unwrap();
    profiles.save("cautious", sane(), NOW).unwrap();
    assert_eq!(profiles.last_used(), Some("intraday".to_owned()));
    profiles.save("cautious", sane(), NOW + 9_000).unwrap();
    assert_eq!(
        profiles.last_used(),
        Some("cautious".to_owned()),
        "a newer revision of another profile makes that one the last used"
    );
}
