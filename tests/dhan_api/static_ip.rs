use super::*;

const DOCUMENTED: &str = r#"{
    "modifyDateSecondary": "2026-09-30",
    "secondaryIP": "10.420.43.12",
    "modifyDatePrimary": "2026-09-28",
    "primaryIP": "10.420.29.14"
}"#;

fn documented() -> Whitelist {
    read_whitelist(200, DOCUMENTED).expect("the documented body reads")
}

fn at_ist(day: &str) -> i64 {
    crate::market::clock::day_number_of(day).expect("a date")
        * crate::market::clock::SECONDS_PER_DAY
        - crate::market::clock::IST_OFFSET_SECONDS
}

#[test]
fn the_documented_body_reads_both_addresses_and_both_dates() {
    let found = documented();
    assert_eq!(found.primary.as_deref(), Some("10.420.29.14"));
    assert_eq!(found.secondary.as_deref(), Some("10.420.43.12"));
    assert_eq!(found.primary_open_from.as_deref(), Some("2026-09-28"));
    assert_eq!(found.secondary_open_from.as_deref(), Some("2026-09-30"));
}

#[test]
fn a_declared_address_on_either_slot_is_whitelisted_and_carries_its_date() {
    let found = documented();
    assert_eq!(
        assert_against(Some("10.420.29.14"), &found),
        Assertion::Whitelisted {
            slot: Slot::Primary,
            address: "10.420.29.14".to_owned(),
            open_from: Some("2026-09-28".to_owned()),
        }
    );
    assert_eq!(
        assert_against(Some("10.420.43.12"), &found),
        Assertion::Whitelisted {
            slot: Slot::Secondary,
            address: "10.420.43.12".to_owned(),
            open_from: Some("2026-09-30".to_owned()),
        }
    );
    let description = assert_against(Some("10.420.29.14"), &found).describe();
    assert!(description.contains("primary"), "{description}");
    assert!(description.contains("2026-09-28"), "{description}");
}

#[test]
fn a_mismatch_refuses_placement_and_says_when_it_can_be_corrected() {
    let assertion = assert_against(Some("10.420.29.15"), &documented());
    let Assertion::Mismatch {
        declared,
        recorded,
        soonest_change,
    } = &assertion
    else {
        panic!("an address on neither slot is a mismatch, got {assertion:?}");
    };
    assert_eq!(declared, "10.420.29.15");
    assert!(recorded.contains("10.420.29.14"), "{recorded}");
    assert!(recorded.contains("10.420.43.12"), "{recorded}");
    assert_eq!(
        soonest_change.as_deref(),
        Some("2026-09-28"),
        "the earlier of the two dates is the one that bounds a correction"
    );
    assert!(!assertion.permits_placement());

    let detail = assertion.describe();
    assert!(detail.contains("2026-09-28"), "{detail}");
    assert!(
        detail.contains("cannot be corrected before then"),
        "the seven-day lock is the whole point of reporting the date: {detail}"
    );
}

#[test]
fn an_undeclared_address_asserts_nothing_but_still_reports_the_record() {
    let assertion = assert_against(None, &documented());
    let Assertion::Undeclared { recorded } = &assertion else {
        panic!("with nothing declared there is nothing to compare, got {assertion:?}");
    };
    assert!(recorded.contains("10.420.29.14"), "{recorded}");
    assert!(!assertion.permits_placement());
    assert!(assertion.describe().contains(DECLARED_VARIABLE));
}

#[test]
fn a_whitelist_that_will_not_read_is_unknown_and_never_a_mismatch() {
    for (status, body) in [
        (200, ""),
        (200, "not json"),
        (200, "{}"),
        (200, r#"{"primaryIP": "", "secondaryIP": null}"#),
        (401, r#"{"errorMessage":"invalid token"}"#),
        (404, ""),
        (500, r#"{"errorMessage":"try again"}"#),
    ] {
        let refusal =
            read_whitelist(status, body).expect_err("nothing here names a whitelisted address");
        let assertion = Assertion::Unreadable { detail: refusal };
        assert!(
            !assertion.permits_placement(),
            "an unknown whitelist must refuse placement, not permit it"
        );
        assert!(assertion.describe().contains("unknown rather than wrong"));
    }

    let partial = read_whitelist(200, r#"{"primaryIP": "10.1.1.1"}"#).expect("one slot is enough");
    assert_eq!(partial.primary.as_deref(), Some("10.1.1.1"));
    assert_eq!(partial.secondary, None);
    assert_eq!(
        assert_against(Some("10.1.1.1"), &partial),
        Assertion::Whitelisted {
            slot: Slot::Primary,
            address: "10.1.1.1".to_owned(),
            open_from: None,
        }
    );
}

#[test]
fn the_lock_note_turns_a_date_into_the_days_an_operator_has_to_wait() {
    let today = at_ist("2026-09-23");
    assert_eq!(days_until("2026-09-28", today), Some(5));
    assert_eq!(days_until("2026-09-23", today), Some(0));
    assert_eq!(days_until("2026-09-20", today), Some(-3));
    assert_eq!(days_until("not a date", today), None);

    let ahead = locked_note("2026-09-28", today);
    assert!(ahead.contains("5 day(s) away"), "{ahead}");
    assert!(ahead.contains("cannot be changed for 7 days"), "{ahead}");

    let passed = locked_note("2026-09-20", today);
    assert!(passed.contains("can be changed now"), "{passed}");
    assert!(locked_note("13/09/2026", today).contains("not a date"));
}

#[tokio::test]
async fn the_read_reaches_the_documented_path_with_the_session_headers() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let served = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0; 2048];
        let size = socket.read(&mut buffer).await.unwrap();
        let request = std::str::from_utf8(&buffer[..size]).unwrap();
        assert!(
            request.starts_with("GET /ip/getIP HTTP/1.1"),
            "the whitelist read must use the documented path: {request}"
        );
        assert!(
            request.contains("access-token: test-token\r\n"),
            "{request}"
        );
        assert!(request.contains("client-id: 1000000003\r\n"), "{request}");
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{DOCUMENTED}",
            DOCUMENTED.len()
        );
        socket.write_all(reply.as_bytes()).await.unwrap();
    });

    let assertion = fetch(
        "1000000003",
        "test-token",
        &base,
        &crate::dhan_api::fixtures::idle(),
    )
    .await;
    assert!(
        !matches!(assertion, Assertion::Unreadable { .. }),
        "a documented body over a live socket must read: {}",
        assertion.describe()
    );
    served.await.expect("the mock served the read");
}
