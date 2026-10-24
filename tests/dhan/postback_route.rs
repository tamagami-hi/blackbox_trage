use super::*;

#[test]
fn the_postback_route_is_its_own_path_without_a_trailing_slash() {
    for (url, route) in [
        (
            "https://algogon.xyz/dhan/order-updates",
            "/dhan/order-updates",
        ),
        (
            "https://algogon.xyz/dhan/order-updates/",
            "/dhan/order-updates",
        ),
        (
            "http://127.0.0.1:8081/dhan/order-updates?app=blackbox",
            "/dhan/order-updates",
        ),
    ] {
        assert_eq!(
            route_of(&parse_public_route(POSTBACK_VARIABLE, url).unwrap()),
            route
        );
    }
}

#[test]
fn a_postback_url_that_cannot_be_served_as_its_own_route_is_refused() {
    for url in [
        "https://algogon.xyz",
        "https://algogon.xyz/",
        "ftp://algogon.xyz/dhan/order-updates",
        "file:///dhan/order-updates",
        "not a URL",
        "https://user:pass@algogon.xyz/dhan/order-updates",
        "https://algogon.xyz/dhan/order-updates#fragment",
        "https://algogon.xyz/dhan/{id}",
    ] {
        assert!(
            parse_public_route(POSTBACK_VARIABLE, url).is_err(),
            "{url} must be refused"
        );
    }
}

#[test]
fn a_refusal_names_the_variable_that_is_wrong() {
    let error = format!(
        "{:#}",
        parse_public_route(POSTBACK_VARIABLE, "https://algogon.xyz").unwrap_err()
    );
    assert!(error.contains("DHAN_POSTBACK_URL"), "{error}");
}
