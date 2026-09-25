use super::*;

const DOCUMENTED: &str = r#"{"orderId":"112111182198","orderStatus":"PENDING"}"#;

fn accepted(outcome: &Outcome) -> (&str, &Stated) {
    match outcome {
        Outcome::Accepted { order_id, stated } => (order_id.as_str(), stated),
        other => panic!("expected an accepted order, got {other:?}"),
    }
}

#[test]
fn the_documented_reply_reads_as_an_accepted_order_at_the_exchange() {
    let outcome = read_placement(200, DOCUMENTED);
    let (order_id, stated) = accepted(&outcome);
    assert_eq!(order_id, "112111182198");
    assert_eq!(*stated, Stated::Known(Status::Pending));
    assert!(Status::Pending.at_exchange());
    assert!(!Status::Transit.at_exchange());
}

#[test]
fn an_order_id_is_read_whether_it_arrives_as_a_string_or_a_number() {
    for body in [
        r#"{"orderId":"112111182198","orderStatus":"TRANSIT"}"#,
        r#"{"orderId":112111182198,"orderStatus":"TRANSIT"}"#,
        r#"{"order_id":"112111182198","order_status":"transit"}"#,
        r#"{"orderId":" 112111182198 ","orderStatus":" Transit "}"#,
    ] {
        let outcome = read_placement(200, body);
        let (order_id, stated) = accepted(&outcome);
        assert_eq!(order_id, "112111182198", "{body} lost its order id");
        assert_eq!(*stated, Stated::Known(Status::Transit), "{body}");
    }
}

#[test]
fn every_documented_status_is_recognised_and_nothing_else_is_guessed() {
    for (text, expected) in [
        ("TRANSIT", Status::Transit),
        ("PENDING", Status::Pending),
        ("PART_TRADED", Status::PartTraded),
        ("TRADED", Status::Traded),
        ("CANCELLED", Status::Cancelled),
        ("EXPIRED", Status::Expired),
    ] {
        let body = format!(r#"{{"orderId":"1","orderStatus":"{text}"}}"#);
        let outcome = read_placement(200, &body);
        let (_, stated) = accepted(&outcome);
        assert_eq!(*stated, Stated::Known(expected));
        assert_eq!(expected.label(), text);
    }

    let outcome = read_placement(200, r#"{"orderId":"1","orderStatus":"SOMETHING_NEW"}"#);
    let (order_id, stated) = accepted(&outcome);
    assert_eq!(order_id, "1");
    assert_eq!(*stated, Stated::Unrecognised("SOMETHING_NEW".to_owned()));
    assert!(stated.describe().contains("unrecognised"));

    let outcome = read_placement(200, r#"{"orderId":"1"}"#);
    let (_, stated) = accepted(&outcome);
    assert_eq!(*stated, Stated::Absent);
}

#[test]
fn a_rejected_status_is_a_refusal_that_still_names_the_order() {
    let outcome = read_placement(
        200,
        r#"{"orderId":"112111182198","orderStatus":"REJECTED","errorMessage":"insufficient funds"}"#,
    );
    match &outcome {
        Outcome::Rejected {
            order_id, detail, ..
        } => {
            assert_eq!(order_id.as_deref(), Some("112111182198"));
            assert!(detail.contains("insufficient funds"), "{detail}");
        }
        other => panic!("a rejected status must not read as {other:?}"),
    }

    let bare = read_placement(200, r#"{"orderId":"1","orderStatus":"REJECTED"}"#);
    match &bare {
        Outcome::Rejected {
            order_id, detail, ..
        } => {
            assert_eq!(order_id.as_deref(), Some("1"));
            assert!(detail.contains("without naming a reason"), "{detail}");
        }
        other => panic!("a rejected status must not read as {other:?}"),
    }
}

#[test]
fn a_client_error_naming_no_order_is_a_refusal_and_a_server_error_is_not() {
    let body = r#"{"errorType":"Input_Exception","errorCode":"DH-905","errorMessage":"bad field"}"#;
    match read_placement(400, body) {
        Outcome::Rejected {
            order_id, detail, ..
        } => {
            assert_eq!(order_id, None);
            assert!(detail.contains("bad field"), "{detail}");
            assert!(detail.contains("errorCode DH-905"), "{detail}");
        }
        other => panic!("a 400 with an error envelope is a refusal, not {other:?}"),
    }
    for status in [401_u16, 403, 429] {
        assert!(
            matches!(read_placement(status, body), Outcome::Rejected { .. }),
            "HTTP {status} with an error envelope should refuse"
        );
    }
    for status in [500_u16, 502, 503] {
        match read_placement(status, body) {
            Outcome::Unknown { detail } => assert!(detail.contains("bad field"), "{detail}"),
            other => panic!("HTTP {status} may follow a placement, so it is not {other:?}"),
        }
    }
}

#[test]
fn nothing_unreadable_is_ever_reported_as_failed() {
    let unreadable = [
        (200, ""),
        (200, "   "),
        (200, "{}"),
        (200, r#"{"errorType":"","errorCode":"","errorMessage":""}"#),
        (200, r#"{"orderStatus":"PENDING"}"#),
        (200, r#"{"orderId":"","orderStatus":"PENDING"}"#),
        (400, "<html><title>400 Bad Request</title></html>"),
        (502, "<html><title>502 Bad Gateway</title></html>"),
        (200, "not json at all"),
    ];
    for (status, body) in unreadable {
        let outcome = read_placement(status, body);
        assert!(
            matches!(outcome, Outcome::Unknown { .. }),
            "HTTP {status} {body:?} read as {outcome:?}, and an unknown order must not read as \
             failed or filled"
        );
        assert!(outcome.describe().contains("reconciled"));
    }
}

#[test]
fn a_detail_stays_one_bounded_line_fit_for_a_journal_record() {
    let noisy = serde_json::json!({ "errorMessage": "a\nb\tc ".repeat(80) }).to_string();
    let outcome = read_placement(400, &noisy);
    let Outcome::Rejected { detail, .. } = outcome else {
        panic!("a 400 with an error envelope is a refusal, not {outcome:?}");
    };
    assert!(!detail.contains('\n'), "{detail}");
    assert!(!detail.contains('\t'), "{detail}");
    assert!(
        detail.chars().count() <= 220,
        "a detail of {} characters would bloat every journal line",
        detail.chars().count()
    );
    assert!(detail.ends_with("..."), "{detail}");
}
