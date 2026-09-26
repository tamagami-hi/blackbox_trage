use super::*;

const EVERY: [Delivery; 4] = [
    Delivery::Accepted,
    Delivery::NoLoginPending,
    Delivery::Invalid,
    Delivery::TooManyAttempts,
];

#[test]
fn the_page_loads_its_style_and_script_from_files_because_the_edge_forbids_inline() {
    for delivery in EVERY {
        let html = render(&outcome(&delivery), Some("https://console.algogon.xyz/"));
        assert!(html.contains(&format!("href=\"{STYLE_PATH}\"")));
        assert!(html.contains(&format!("<script src=\"{SCRIPT_PATH}\" defer></script>")));
        assert!(
            !html.contains("<style"),
            "an inline style block is refused by the CSP"
        );
        assert!(
            !html.contains("style=\""),
            "an inline style attribute is refused by the CSP"
        );
        assert_eq!(
            html.matches("<script").count(),
            1,
            "the only script is the external one; an inline script is refused by the CSP"
        );
    }
}

#[test]
fn both_assets_live_under_the_path_the_public_edge_forwards_to_the_engine() {
    assert!(STYLE_PATH.starts_with("/dhan/"));
    assert!(SCRIPT_PATH.starts_with("/dhan/"));
}

#[test]
fn each_outcome_keeps_its_status_and_a_tone_that_matches_it() {
    let accepted = outcome(&Delivery::Accepted);
    assert_eq!(accepted.status, StatusCode::OK);
    assert_eq!(accepted.tone, Tone::Done);
    assert_eq!(
        outcome(&Delivery::NoLoginPending).status,
        StatusCode::CONFLICT
    );
    assert_eq!(outcome(&Delivery::Invalid).status, StatusCode::BAD_REQUEST);
    assert_eq!(
        outcome(&Delivery::TooManyAttempts).status,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_ne!(outcome(&Delivery::Invalid).tone, Tone::Done);
}

#[test]
fn the_console_address_is_escaped_into_the_page() {
    let html = render(
        &outcome(&Delivery::Accepted),
        Some("https://console.example/\"><script>alert(1)</script>"),
    );
    assert!(!html.contains("<script>alert"));
    assert!(html.contains("&quot;&gt;&lt;script&gt;"));
}

#[test]
fn without_a_console_address_the_page_offers_no_link_and_names_no_target() {
    let html = render(&outcome(&Delivery::Accepted), None);
    assert!(html.contains("data-console=\"\""));
    assert!(!html.contains("class=\"return\""));
}

#[test]
fn only_an_http_address_is_accepted_as_the_console() {
    assert_eq!(
        console_from(" https://console.algogon.xyz "),
        Some("https://console.algogon.xyz/".to_owned())
    );
    assert_eq!(console_from("javascript:alert(1)"), None);
    assert_eq!(console_from("data:text/html,hi"), None);
    assert_eq!(console_from("not a url"), None);
    assert_eq!(console_from(""), None);
}

#[test]
fn the_page_never_carries_a_token() {
    for delivery in EVERY {
        let html = render(&outcome(&delivery), Some("https://console.algogon.xyz/"));
        assert!(!html.to_lowercase().contains("tokenid"));
    }
}
