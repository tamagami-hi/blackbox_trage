use super::*;

use crate::market::clock::day_number_of;

fn noon_on(date: &str) -> i64 {
    (day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS + 12 * 3600)
        * 1_000
}

fn record_on(date: &str, severity: Severity, text: &str) -> Record {
    Record {
        at_ms: noon_on(date),
        severity,
        source: "phase".to_owned(),
        text: text.to_owned(),
    }
}

#[test]
fn a_record_round_trips_through_its_day_file() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();

    append(
        root,
        &record_on("2026-09-21", Severity::Info, "engine started"),
    )
    .unwrap();
    append(root, &record_on("2026-09-21", Severity::Error, "feed died")).unwrap();

    let records = read(root, "2026-09-21").unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].text, "engine started");
    assert_eq!(records[0].severity, Severity::Info);
    assert_eq!(records[1].severity, Severity::Error);
}

#[test]
fn records_are_filed_by_ist_day_not_by_utc_day() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();

    let just_after_ist_midnight = (day_number_of("2026-09-22").unwrap() * clock::SECONDS_PER_DAY
        - clock::IST_OFFSET_SECONDS
        + 60)
        * 1_000;
    append(
        root,
        &Record {
            at_ms: just_after_ist_midnight,
            severity: Severity::Info,
            source: "phase".to_owned(),
            text: "00:01 IST".to_owned(),
        },
    )
    .unwrap();

    assert_eq!(read(root, "2026-09-22").unwrap().len(), 1);
    assert!(read(root, "2026-09-21").unwrap().is_empty());
}

#[test]
fn an_absent_day_reads_as_empty_rather_than_failing() {
    let directory = tempfile::tempdir().unwrap();
    assert!(read(directory.path(), "2026-01-01").unwrap().is_empty());
}

#[test]
fn a_malformed_day_is_refused_before_touching_the_filesystem() {
    let directory = tempfile::tempdir().unwrap();
    assert!(read(directory.path(), "not-a-day").is_err());
    assert!(read(directory.path(), "2026-02-30").is_err());
    assert!(read(directory.path(), "../secrets").is_err());
}

#[test]
fn a_corrupt_line_is_skipped_rather_than_discarding_the_day() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    append(root, &record_on("2026-09-21", Severity::Info, "good")).unwrap();
    std::fs::OpenOptions::new()
        .append(true)
        .open(root.join("2026-09-21.jsonl"))
        .map(|mut file| {
            use std::io::Write;
            file.write_all(b"{ this is not json\n").unwrap();
        })
        .unwrap();
    append(
        root,
        &record_on("2026-09-21", Severity::Success, "also good"),
    )
    .unwrap();

    let records = read(root, "2026-09-21").unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].text, "also good");
}

#[test]
fn days_are_listed_newest_first_and_ignore_foreign_files() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    for date in ["2026-09-19", "2026-09-21", "2026-09-20"] {
        append(root, &record_on(date, Severity::Info, "x")).unwrap();
    }
    std::fs::write(root.join("notes.txt"), b"ignore me").unwrap();
    std::fs::write(root.join("garbage.jsonl"), b"ignore me").unwrap();

    assert_eq!(days(root), vec!["2026-09-21", "2026-09-20", "2026-09-19"]);
}

#[test]
fn the_sweep_keeps_exactly_the_retention_window_including_today() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let today = day_number_of("2026-09-21").unwrap();

    for offset in 0..12 {
        let day = clock::iso_date(today - offset);
        append(root, &record_on(&day, Severity::Info, "x")).unwrap();
    }
    assert_eq!(days(root).len(), 12);

    sweep(root, noon_on("2026-09-21") / 1_000).unwrap();

    let remaining = days(root);
    assert_eq!(remaining.len(), RETENTION_DAYS as usize);
    assert_eq!(remaining.first().unwrap(), "2026-09-21");
    assert_eq!(
        remaining.last().unwrap(),
        &clock::iso_date(today - RETENTION_DAYS + 1),
        "the oldest kept day is today minus six"
    );
}

#[test]
fn a_detached_journal_silently_discards_rather_than_panicking() {
    let journal = Journal::detached();
    assert!(!journal.is_attached());
    journal.append(record_on("2026-09-21", Severity::Info, "dropped"));
    journal.sweep();
}
