use super::*;
use crate::box_arbitrage::execution::records::Event;
use crate::box_arbitrage::execution::support::{entry, record};

const PUBLISHED_CHECK_VALUE: u32 = 0xCBF4_3926;

fn framed(seq: u64) -> String {
    frame(&record(seq, Event::EntryIntent(Box::new(entry(45_000))))).expect("the record encodes")
}

#[test]
fn the_published_crc32_check_value_holds() {
    assert_eq!(crc32(b"123456789"), PUBLISHED_CHECK_VALUE);
    assert_eq!(crc32(b""), 0);
}

#[test]
fn a_framed_record_round_trips_through_its_own_checksum() {
    let original = record(1, Event::EntryIntent(Box::new(entry(45_000))));
    let line = frame(&original).expect("the record encodes");
    let parsed = parse(line.trim_end()).expect("the record parses");
    assert_eq!(parsed, original);
}

#[test]
fn money_survives_the_round_trip_as_exact_units() {
    let original = record(1, Event::EntryIntent(Box::new(entry(45_000))));
    let line = frame(&original).expect("the record encodes");
    let parsed = parse(line.trim_end()).expect("the record parses");
    let Event::EntryIntent(round_tripped) = parsed.event else {
        panic!("the event changed shape");
    };
    assert_eq!(round_tripped.margin_units, 4_500_000_000);
    assert_eq!(round_tripped.debit_units, 4_800_000_000);
}

#[test]
fn a_clean_file_replays_every_record_with_no_torn_tail() {
    let bytes = format!("{}{}", framed(1), framed(2)).into_bytes();
    let outcome = replay(&bytes).expect("the file replays");
    assert_eq!(outcome.records.len(), 2);
    assert!(outcome.torn_tail.is_none());
    assert_eq!(outcome.accepted_bytes, bytes.len() as u64);
    assert_eq!(outcome.next_sequence(), 3);
}

#[test]
fn a_cut_final_record_is_a_torn_tail_and_the_earlier_ones_survive() {
    let mut bytes = format!("{}{}", framed(1), framed(2)).into_bytes();
    let whole = bytes.len();
    bytes.truncate(whole - 40);
    let outcome = replay(&bytes).expect("a cut tail does not fail the file");
    assert_eq!(outcome.records.len(), 1);
    assert_eq!(outcome.torn_tail, Some(Damage::Truncated));
    assert_eq!(outcome.next_sequence(), 2);
}

#[test]
fn a_damaged_final_record_is_reported_rather_than_replayed() {
    let mut line = framed(2);
    line.insert(20, 'x');
    let bytes = format!("{}{line}", framed(1)).into_bytes();
    let outcome = replay(&bytes).expect("damage at the tail does not fail the file");
    assert_eq!(outcome.records.len(), 1);
    assert!(matches!(outcome.torn_tail, Some(Damage::Checksum { .. })));
}

#[test]
fn damage_before_the_tail_fails_the_whole_replay() {
    let mut first = framed(1);
    first.insert(20, 'x');
    let bytes = format!("{first}{}", framed(2)).into_bytes();
    let damage = replay(&bytes).expect_err("mid-file damage is not recoverable");
    assert!(matches!(damage, Damage::Checksum { .. }));
}

#[test]
fn a_missing_sequence_number_fails_the_replay() {
    let bytes = format!("{}{}", framed(1), framed(3)).into_bytes();
    let damage = replay(&bytes).expect_err("a gap is not recoverable");
    assert_eq!(
        damage,
        Damage::SequenceGap {
            expected: 2,
            found: 3
        }
    );
}

#[test]
fn a_record_written_by_a_newer_version_is_refused() {
    let mut original = record(1, Event::EntryIntent(Box::new(entry(45_000))));
    original.v = JOURNAL_VERSION + 1;
    let line = frame(&original).expect("the record encodes");
    let damage = parse(line.trim_end()).expect_err("a newer version is refused");
    assert_eq!(damage, Damage::UnknownVersion(JOURNAL_VERSION + 1));
}

#[test]
fn a_line_without_a_checksum_is_malformed() {
    assert!(matches!(parse("{\"v\":1}"), Err(Damage::Malformed(_))));
    assert!(matches!(parse("zz {\"v\":1}"), Err(Damage::Malformed(_))));
}

#[tokio::test]
async fn opening_a_torn_journal_truncates_it_so_the_next_append_replays_cleanly() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution.jsonl");

    let (mut journal, fresh) = Journal::open(path.clone()).await.expect("a new journal");
    assert!(fresh.records.is_empty());
    journal
        .append(1, Event::EntryIntent(Box::new(entry(45_000))))
        .await
        .expect("the first record is durable");

    let mut bytes = tokio::fs::read(&path).await.expect("the file is readable");
    bytes.extend_from_slice(b"deadbeef {\"v\":1,\"seq\":2");
    tokio::fs::write(&path, &bytes)
        .await
        .expect("the tear lands");

    let (mut reopened, torn) = Journal::open(path.clone())
        .await
        .expect("a torn journal opens");
    assert_eq!(torn.records.len(), 1);
    assert_eq!(torn.torn_tail, Some(Damage::Truncated));
    assert_eq!(torn.discarded_bytes, 23);

    reopened
        .append(2, Event::EntryIntent(Box::new(entry(46_000))))
        .await
        .expect("the next record appends");
    let after = tokio::fs::read(&path).await.expect("the file is readable");
    let outcome = replay(&after).expect("the truncated journal replays");
    assert_eq!(outcome.records.len(), 2);
    assert!(outcome.torn_tail.is_none());
}

#[tokio::test]
async fn a_corrupt_journal_refuses_to_open_rather_than_dropping_records() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution.jsonl");
    let bytes = format!("{}{}", framed(1), framed(3));
    tokio::fs::write(&path, bytes.as_bytes())
        .await
        .expect("the file lands");

    let error = Journal::open(path)
        .await
        .expect_err("a sequence gap blocks the open");
    assert!(error.to_string().contains("corrupt"));
}

#[test]
fn a_tail_torn_through_a_multibyte_character_is_a_torn_tail_not_a_corrupt_file() {
    let second = frame(&record(
        2,
        Event::Intervention(crate::box_arbitrage::execution::records::Intervention {
            intent: "0000-00-00-000001".to_owned(),
            detail: "the broker refused a limit of ₹351".to_owned(),
            exit_charges_units: 0,
        }),
    ))
    .expect("the record encodes");
    let cut = second.find('₹').expect("the rupee sign is in the body") + 1;
    let mut bytes = framed(1).into_bytes();
    bytes.extend_from_slice(&second.as_bytes()[..cut]);

    let outcome = replay(&bytes).expect("a tear inside a character is still a tear");

    assert_eq!(outcome.records.len(), 1);
    assert_eq!(outcome.torn_tail, Some(Damage::Truncated));
}

#[tokio::test]
async fn a_failed_append_is_cut_back_so_the_next_record_replays_cleanly() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution.jsonl");
    let (mut journal, _) = Journal::open(path.clone()).await.expect("a new journal");
    journal
        .append(1, Event::EntryIntent(Box::new(entry(45_000))))
        .await
        .expect("the first record is durable");
    let mut bytes = tokio::fs::read(&path).await.expect("the file is readable");
    bytes.extend_from_slice(b"deadbeef {\"v\":1,\"seq\":2");
    tokio::fs::write(&path, &bytes)
        .await
        .expect("the partial write a full disk leaves");

    journal.restore().await;
    journal
        .append(2, Event::EntryIntent(Box::new(entry(46_000))))
        .await
        .expect("the next record appends");
    journal
        .append(3, Event::EntryIntent(Box::new(entry(47_000))))
        .await
        .expect("and the one after");

    let after = tokio::fs::read(&path).await.expect("the file is readable");
    let outcome = replay(&after).expect("the journal replays");
    assert_eq!(outcome.records.len(), 3);
    assert!(outcome.torn_tail.is_none());
}

#[tokio::test]
async fn a_write_that_cannot_be_undone_refuses_every_later_record() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution.jsonl");
    let (mut journal, _) = Journal::open(path.clone()).await.expect("a new journal");
    journal
        .append(1, Event::EntryIntent(Box::new(entry(45_000))))
        .await
        .expect("the first record is durable");
    journal.fail_writes().await;

    assert!(
        journal
            .append(2, Event::EntryIntent(Box::new(entry(46_000))))
            .await
            .is_err()
    );
    let refused = journal
        .append(3, Event::EntryIntent(Box::new(entry(47_000))))
        .await
        .expect_err("nothing may land after an append that could not be undone");

    assert!(
        format!("{refused:#}").contains("refuses further records"),
        "{refused:#}"
    );
    let (_, reopened) = Journal::open(path.clone())
        .await
        .expect("the journal reopens");
    assert_eq!(reopened.records.len(), 1);
}
