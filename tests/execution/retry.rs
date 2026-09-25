use super::*;

fn status(status: Status, requested: bool) -> Ending {
    Ending::Status {
        status,
        code: None,
        reason: None,
        requested,
    }
}

fn placed(code: &str) -> Ending {
    Ending::Placement {
        code: Some(code.to_owned()),
    }
}

#[test]
fn an_order_that_expired_unfilled_is_retried() {
    assert_eq!(classify(&status(Status::Expired, false)), Class::Retry);
}

#[test]
fn a_cancel_the_engine_did_not_ask_for_is_retried_and_one_it_asked_for_is_not() {
    assert_eq!(classify(&status(Status::Cancelled, false)), Class::Retry);
    assert_eq!(
        classify(&status(Status::Cancelled, true)),
        Class::Rewind,
        "the engine cancels only while it rewinds"
    );
}

#[test]
fn a_rejection_rewinds_at_once_while_the_could_not_fill_list_is_empty() {
    assert!(
        COULD_NOT_FILL.is_empty(),
        "the list widens only from a live capture"
    );
    for (code, reason) in [
        (Some("16387"), Some("RMS: margin exceeds")),
        (Some("16283"), Some("price outside the band")),
        (None, Some("no liquidity")),
        (None, None),
    ] {
        let ending = Ending::Status {
            status: Status::Rejected,
            code: code.map(ToOwned::to_owned),
            reason: reason.map(ToOwned::to_owned),
            requested: false,
        };
        assert_eq!(classify(&ending), Class::Rewind, "{ending:?}");
    }
}

#[test]
fn the_placement_codes_that_rewind_at_once() {
    for code in ["DH-901", "DH-902", "DH-903", "DH-905", "DH-906", "DH-907"] {
        assert_eq!(classify(&placed(code)), Class::Rewind, "{code}");
    }
    assert_eq!(classify(&Ending::Placement { code: None }), Class::Rewind);
}

#[test]
fn a_rate_limited_placement_is_retried_once_the_pacer_grants() {
    assert_eq!(classify(&placed("DH-904")), Class::Retry);
}

#[test]
fn a_network_error_or_a_state_still_in_transit_is_read_first_never_retried_blind() {
    for code in ["DH-908", "DH-909"] {
        assert_eq!(classify(&placed(code)), Class::ReadFirst, "{code}");
    }
    assert_eq!(classify(&status(Status::Transit, false)), Class::ReadFirst);
}

#[test]
fn a_paper_leg_the_book_could_not_fill_at_its_limit_is_retried() {
    assert_eq!(classify(&Ending::PaperShort), Class::Retry);
}
