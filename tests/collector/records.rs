use super::*;

const KEPT_FOREVER: [&str; 7] = [
    "execution_box",
    "execution_order",
    "execution_fill",
    "execution_event",
    "box_figures",
    "broker_message",
    "charge_check",
];

fn rust_sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("the source tree is readable") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            rust_sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn the_daily_prune_names_only_the_seven_day_tables() {
    let statements = prune_statements();
    assert_eq!(statements.len(), PRUNED.len());
    for statement in &statements {
        assert!(
            KEPT_FOREVER.iter().all(|kept| !statement.contains(kept)),
            "{statement} would delete a table kept forever (REC-8)"
        );
    }
    for table in ["activity_record", "pipeline_run", "limit_usage"] {
        assert!(
            statements.iter().any(|statement| statement.contains(table)),
            "{table} is kept seven days, so the prune covers it"
        );
    }
}

#[test]
fn no_source_file_has_a_delete_path_for_a_table_kept_forever() {
    let mut files = Vec::new();
    rust_sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file is readable");
        for kept in KEPT_FOREVER {
            for verb in ["DELETE FROM", "TRUNCATE"] {
                assert!(
                    !text.contains(&format!("{verb} {kept}")),
                    "{} deletes from {kept}, which REC-8 keeps forever",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn the_sources_are_the_last_seven_days_of_each_kept_file_and_never_the_journal() {
    let execution = tempfile::tempdir().expect("a scratch directory");
    let activity = tempfile::tempdir().expect("a scratch directory");
    let today = clock::day_number_of("2026-10-01").expect("a day");
    let oldest = clock::iso_date(today - RECENT_DAYS + 1);
    let too_old = clock::iso_date(today - RECENT_DAYS);
    for name in [
        "postbacks-2026-10-01.jsonl".to_owned(),
        "order-updates-2026-10-01.jsonl".to_owned(),
        "charges-2026-10-01.json".to_owned(),
        "execution-2026-10-01.jsonl".to_owned(),
        format!("postbacks-{oldest}.jsonl"),
        format!("postbacks-{too_old}.jsonl"),
    ] {
        std::fs::write(execution.path().join(name), "").expect("a file is written");
    }
    std::fs::write(activity.path().join("2026-10-01.jsonl"), "").expect("an activity day");

    let found = sources(today, execution.path(), activity.path());
    let kinds: Vec<(Kind, &str)> = found
        .iter()
        .map(|source| (source.kind, source.day.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (Kind::Broker(POSTBACKS), "2026-10-01"),
            (Kind::Broker(broker::ORDER_STREAM), "2026-10-01"),
            (Kind::Activity, "2026-10-01"),
            (Kind::Charges, "2026-10-01"),
            (Kind::Broker(POSTBACKS), oldest.as_str()),
        ]
    );
}
