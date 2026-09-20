use super::*;

static GATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn exclusive() -> std::sync::MutexGuard<'static, ()> {
    GATE_LOCK.lock().unwrap_or_else(|error| {
        GATE_LOCK.clear_poison();
        error.into_inner()
    })
}

#[test]
fn accepts_the_public_https_callback_and_a_loopback_one() {
    for url in [
        "https://algogon.xyz/dhan/callback",
        "http://127.0.0.1:8081/dhan/callback",
        "https://console.algogon.xyz/dhan/callback?app=blackbox",
    ] {
        assert!(
            parse_public_route(REDIRECT_VARIABLE, url).is_ok(),
            "{url} must be accepted"
        );
    }
}

#[test]
fn refuses_a_redirect_that_cannot_be_served_as_its_own_route() {
    for url in [
        "https://algogon.xyz",
        "https://algogon.xyz/",
        "ws://algogon.xyz/dhan/callback",
        "file:///dhan/callback",
        "not a URL",
        "https://user:pass@algogon.xyz/dhan/callback",
        "https://algogon.xyz/dhan/callback#fragment",
        "https://algogon.xyz/dhan/callback?tokenId=pinned",
        "https://algogon.xyz/dhan/{id}",
    ] {
        assert!(
            parse_public_route(REDIRECT_VARIABLE, url).is_err(),
            "{url} must be refused"
        );
    }
}

#[test]
fn the_route_is_the_redirect_path_without_a_trailing_slash() {
    assert_eq!(
        route_of(
            &parse_public_route(REDIRECT_VARIABLE, "https://algogon.xyz/dhan/callback/").unwrap()
        ),
        "/dhan/callback"
    );
}

#[test]
fn decodes_exactly_one_nonempty_printable_token() {
    let redirect = Url::parse("https://algogon.xyz/dhan/callback").unwrap();
    assert_eq!(callback_token("tokenId=a%2Bb", &redirect).unwrap(), "a+b");
    for query in [
        "",
        "error=denied",
        "tokenId=",
        "tokenId=a&tokenId=b",
        "tokenId=secret&token%49d=other",
        "tokenId=secret%20value",
        "tokenId=secret%00",
        "tokenId=secret%0A",
        "tokenId=%C3%A9",
        "tokenId=secret&unexpected=value",
    ] {
        let error = callback_token(query, &redirect).unwrap_err();
        assert!(
            !format!("{error:#}").contains("secret"),
            "an error must never echo the token back"
        );
    }
}

#[test]
fn preserves_registered_query_pairs_and_their_multiplicity() {
    let redirect =
        Url::parse("https://algogon.xyz/dhan/callback?app=dhan&app=dhan&mode=login").unwrap();
    assert!(callback_token("mode=login&tokenId=x&app=dhan&app=dhan", &redirect).is_ok());
    for query in [
        "tokenId=x",
        "app=other&app=dhan&mode=login&tokenId=x",
        "app=dhan&mode=login&tokenId=x",
        "app=dhan&app=dhan&app=dhan&mode=login&tokenId=x",
        "app=dhan&mode=login&mode=login&tokenId=x",
    ] {
        assert!(callback_token(query, &redirect).is_err());
    }
}

#[test]
fn limits_the_complete_callback_url_to_8192_bytes() {
    let redirect = Url::parse("https://algogon.xyz/dhan/callback").unwrap();
    let length = MAX_CALLBACK_BYTES - redirect.as_str().len() - "?tokenId=".len();
    let at_limit = format!("tokenId={}", "a".repeat(length));
    assert!(callback_token(&at_limit, &redirect).is_ok());
    assert!(callback_token(&format!("{at_limit}a"), &redirect).is_err());
}

#[test]
fn a_callback_arriving_with_no_login_pending_is_refused() {
    let _exclusive = exclusive();
    assert_eq!(deliver("tokenId=whatever"), Delivery::NoLoginPending);
}

#[test]
fn a_public_callback_survives_junk_without_losing_the_real_token() {
    let _exclusive = exclusive();
    let redirect = Url::parse("https://algogon.xyz/dhan/callback").unwrap();
    let (gate, mut receiver) = begin(redirect);

    assert_eq!(
        deliver("tokenId=a&tokenId=b"),
        Delivery::Invalid,
        "a malformed callback must not consume the login"
    );
    assert_eq!(deliver("nonsense=1"), Delivery::Invalid);
    assert_eq!(
        deliver("tokenId=real-token"),
        Delivery::Accepted,
        "the genuine callback must still be accepted after junk"
    );
    assert_eq!(receiver.try_recv().unwrap(), "real-token");

    drop(gate);
    assert_eq!(
        deliver("tokenId=late"),
        Delivery::NoLoginPending,
        "the gate closes when the login ends"
    );
}

#[test]
fn a_flood_of_callbacks_is_capped() {
    let _exclusive = exclusive();
    let redirect = Url::parse("https://algogon.xyz/dhan/callback").unwrap();
    let (_gate, _receiver) = begin(redirect);

    let mut capped = false;
    for _ in 0..MAX_ATTEMPTS + 5 {
        if deliver("nonsense=1") == Delivery::TooManyAttempts {
            capped = true;
            break;
        }
    }
    assert!(
        capped,
        "an unauthenticated public route must not be an unbounded proxy to auth.dhan.co"
    );
}

#[test]
fn the_postback_route_is_validated_the_same_way_as_the_callback() {
    assert_eq!(
        route_of(
            &parse_public_route(
                "DHAN_POSTBACK_URL",
                "https://algogon.xyz/dhan/order-updates"
            )
            .unwrap()
        ),
        "/dhan/order-updates"
    );

    for url in [
        "https://algogon.xyz",
        "https://algogon.xyz/",
        "ftp://algogon.xyz/dhan/order-updates",
        "https://algogon.xyz/dhan/{id}",
    ] {
        assert!(
            parse_public_route("DHAN_POSTBACK_URL", url).is_err(),
            "{url} must be refused"
        );
    }
}

#[test]
fn a_refusal_names_the_variable_that_is_wrong() {
    let error = format!(
        "{:#}",
        parse_public_route("DHAN_POSTBACK_URL", "https://algogon.xyz").unwrap_err()
    );
    assert!(
        error.contains("DHAN_POSTBACK_URL"),
        "the message must name the variable to fix, not a generic one: {error}"
    );
}
