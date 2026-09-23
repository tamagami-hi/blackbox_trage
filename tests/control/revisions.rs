use super::*;

use crate::control::fixtures::sane;
use crate::control::profiles::{Band, Duplication};

const NOW: i64 = 1_700_000_000_000;

#[test]
fn saving_persists_a_revision_and_activates_nothing() {
    let mut profiles = Profiles::default();

    let revision = profiles
        .save("intraday", sane(), NOW)
        .expect("it validates");

    assert_eq!(revision, 1);
    assert_eq!(profiles.saved_revision("intraday"), Some(1));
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
    changed.watcher.duplication = Duplication::MultiplePerUnderlying;
    profiles.save("intraday", changed, NOW).expect("saves");
    profiles.apply("intraday", 1, None, NOW).expect("applies");

    let stale = profiles
        .apply("intraday", 2, None, NOW)
        .expect_err("a stale expectation is a conflict, not a last write wins");
    assert!(stale.detail().contains("active revision is 1"));

    let applied = profiles
        .apply("intraday", 2, Some(1), NOW)
        .expect("the correct expectation applies");
    assert_eq!(
        applied.watcher.duplication,
        Duplication::MultiplePerUnderlying
    );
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
