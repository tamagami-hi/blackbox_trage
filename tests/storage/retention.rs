use super::*;

use crate::market::clock::day_number_of;

fn noon_on(date: &str) -> i64 {
    day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS + 12 * 3600
}

fn touch(root: &Path, name: &str) {
    fs::write(root.join(name), b"x").unwrap();
}

#[test]
fn the_window_keeps_today_and_the_thirteen_days_before_it() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let today = day_number_of("2026-09-20").unwrap();

    for offset in 0..20 {
        touch(root, &format!("{}.csv", clock::iso_date(today - offset)));
    }

    let pruned = sweep(root, "", ".csv", RETENTION_DAYS, noon_on("2026-09-20")).unwrap();

    assert_eq!(pruned.len(), 20 - RETENTION_DAYS as usize);
    let remaining = stamped_days(root, "", ".csv");
    assert_eq!(remaining.len(), RETENTION_DAYS as usize);
    assert_eq!(remaining.first().unwrap(), "2026-09-20");
    assert_eq!(
        remaining.last().unwrap(),
        &clock::iso_date(today - RETENTION_DAYS + 1),
        "the oldest kept day is today minus thirteen"
    );
}

#[test]
fn a_sweep_only_touches_files_matching_the_prefix_and_suffix() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();

    touch(root, "2026-01-01.csv");
    touch(root, "2026-01-01.json");
    touch(root, "postbacks-2026-01-01.jsonl");
    touch(root, "settings.json");
    touch(root, "notes.txt");

    let pruned = sweep(root, "", ".csv", RETENTION_DAYS, noon_on("2026-09-20")).unwrap();

    assert_eq!(pruned, vec!["2026-01-01"]);
    assert!(!root.join("2026-01-01.csv").exists());
    assert!(
        root.join("2026-01-01.json").exists(),
        "a different suffix in the same directory must survive"
    );
    assert!(root.join("postbacks-2026-01-01.jsonl").exists());
    assert!(
        root.join("settings.json").exists(),
        "an undated file must never be considered for pruning"
    );
    assert!(root.join("notes.txt").exists());
}

#[test]
fn a_prefixed_journal_is_swept_by_its_date_not_its_prefix() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();

    touch(root, "postbacks-2026-01-01.jsonl");
    touch(root, "postbacks-2026-09-20.jsonl");
    touch(root, "2026-01-01.jsonl");

    let pruned = sweep(
        root,
        "postbacks-",
        ".jsonl",
        RETENTION_DAYS,
        noon_on("2026-09-20"),
    )
    .unwrap();

    assert_eq!(pruned, vec!["2026-01-01"]);
    assert!(!root.join("postbacks-2026-01-01.jsonl").exists());
    assert!(root.join("postbacks-2026-09-20.jsonl").exists());
    assert!(
        root.join("2026-01-01.jsonl").exists(),
        "the same suffix without the prefix must survive"
    );
}

#[test]
fn an_absent_directory_sweeps_to_nothing_rather_than_failing() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("never-created");

    assert!(stamped_days(&root, "", ".csv").is_empty());
    assert_eq!(
        sweep(&root, "", ".csv", RETENTION_DAYS, noon_on("2026-09-20")).unwrap(),
        Vec::<String>::new()
    );
}
