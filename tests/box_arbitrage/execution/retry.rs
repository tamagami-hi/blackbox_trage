use super::*;

fn status(status: Status, requested: bool) -> Ending {
    Ending::Status {
        status,
        code: None,
        reason: None,
        requested,
        confirmed: false,
    }
}

fn rejected(reason: Option<&str>, confirmed: bool) -> Ending {
    Ending::Status {
        status: Status::Rejected,
        code: None,
        reason: reason.map(ToOwned::to_owned),
        requested: false,
        confirmed,
    }
}

fn placed(code: &str, reason: Option<&str>) -> Ending {
    Ending::Placement {
        code: Some(code.to_owned()),
        reason: reason.map(ToOwned::to_owned),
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
fn a_rejection_the_broker_explains_as_unfillable_is_retried() {
    for reason in [
        "Order price is outside the price band",
        "RMS:Rule: Check circuit limit including square off order exceeds",
        "LPP: order price is outside the limit price protection range",
        "16283 : Price out of range",
        "No liquidity in the contract",
    ] {
        assert_eq!(
            classify(&rejected(Some(reason), false)),
            Class::Retry,
            "{reason}"
        );
    }
}

#[test]
fn a_rejection_for_money_account_instrument_or_parameters_rewinds_at_once() {
    for reason in [
        "RMS: Margin Exceeds, Required: 120000.00, Available: 2679.78",
        "Insufficient funds",
        "Security is in ban period",
        "Your IP is not whitelisted",
        "Quantity exceeds the freeze quantity",
        "Invalid price",
        "Account is blocked for trading",
    ] {
        assert_eq!(
            classify(&rejected(Some(reason), false)),
            Class::Rewind,
            "{reason}"
        );
    }
}

#[test]
fn a_refusal_outranks_a_fillability_phrase_in_the_same_reason() {
    assert_eq!(
        classify(&rejected(
            Some("insufficient margin for an order inside the price band"),
            false
        )),
        Class::Rewind,
        "retrying a refusal only spends orders"
    );
}

#[test]
fn an_unexplained_rejection_is_read_back_first_and_rewinds_if_the_read_explains_nothing() {
    assert_eq!(classify(&rejected(None, false)), Class::ReadFirst);
    assert_eq!(
        classify(&rejected(Some("rejected by exchange"), false)),
        Class::ReadFirst
    );
    assert_eq!(classify(&rejected(None, true)), Class::Rewind);
    assert_eq!(
        classify(&rejected(Some("rejected by exchange"), true)),
        Class::Rewind,
        "all or none: what the broker cannot explain is not retried"
    );
}

#[test]
fn the_placement_codes_that_rewind_at_once() {
    for code in [
        "DH-901", "DH-902", "DH-903", "DH-905", "DH-906", "DH-907", "DH-910",
    ] {
        assert_eq!(classify(&placed(code, None)), Class::Rewind, "{code}");
    }
    assert_eq!(
        classify(&Ending::Placement {
            code: None,
            reason: None
        }),
        Class::Rewind
    );
}

#[test]
fn only_an_order_error_that_names_an_unfillable_price_is_retried_at_placement() {
    assert_eq!(
        classify(&placed("DH-906", Some("Order price is out of DPR range"))),
        Class::Retry
    );
    assert_eq!(
        classify(&placed("DH-905", Some("price band field is missing"))),
        Class::Rewind,
        "an input error is the request's fault, and retrying it cannot fill"
    );
    assert_eq!(
        classify(&placed("DH-906", Some("RMS: margin exceeds"))),
        Class::Rewind
    );
}

#[test]
fn a_rate_limited_placement_is_retried_once_the_pacer_grants() {
    assert_eq!(classify(&placed("DH-904", None)), Class::Retry);
}

#[test]
fn a_network_error_or_a_state_still_in_transit_is_read_first_never_retried_blind() {
    for code in ["DH-908", "DH-909"] {
        assert_eq!(classify(&placed(code, None)), Class::ReadFirst, "{code}");
    }
    assert_eq!(classify(&status(Status::Transit, false)), Class::ReadFirst);
}

#[test]
fn a_paper_leg_the_book_could_not_fill_at_its_limit_is_retried() {
    assert_eq!(classify(&Ending::PaperShort), Class::Retry);
}
