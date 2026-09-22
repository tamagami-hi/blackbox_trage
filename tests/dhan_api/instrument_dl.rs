use super::*;

#[test]
fn a_master_is_only_visible_once_it_is_complete_on_disk() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("2026-09-21.csv");
    let bytes = vec![b'x'; 4096];

    persist(&path, &bytes).unwrap();

    assert_eq!(
        std::fs::read(&path).unwrap().len(),
        bytes.len(),
        "persist replaces the destination in one atomic move, never a partial write"
    );
    let leftovers: Vec<String> = std::fs::read_dir(directory.path())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "2026-09-21.csv")
        .collect();
    assert!(
        leftovers.is_empty(),
        "a temporary must not survive a successful write: {leftovers:?}"
    );
}

#[test]
fn replacing_an_existing_master_leaves_no_half_written_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("2026-09-21.csv");
    let first = vec![b'a'; 8192];
    let second = vec![b'b'; 2048];

    persist(&path, &first).unwrap();
    persist(&path, &second).unwrap();

    let stored = std::fs::read(&path).unwrap();
    assert_eq!(stored.len(), 2048);
    assert!(
        stored.iter().all(|byte| *byte == b'b'),
        "the second write must fully replace the first, not overlay it"
    );
}

#[tokio::test]
async fn todays_master_on_disk_is_reused_instead_of_downloaded_again() {
    let directory = tempfile::tempdir().unwrap();
    let existing = directory.path().join("2026-09-21.csv");
    std::fs::write(&existing, vec![b'x'; 4096]).unwrap();

    let outcome = instrument_master_in(directory.path(), "2026-09-21")
        .await
        .unwrap();

    assert!(
        outcome.reused,
        "a master already on disk must be reported as reused, never fetched again"
    );
    assert_eq!(outcome.path, existing);
    assert_eq!(outcome.bytes, 4096);
}
