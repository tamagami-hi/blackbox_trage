use super::*;

#[test]
fn every_ai_crawler_is_named_and_the_wildcard_still_applies() {
    let body = robots_body();

    for agent in AI_CRAWLERS {
        assert!(
            body.contains(&format!("User-agent: {agent}")),
            "{agent} must be named; a wildcard alone is ignored by several of them"
        );
    }
    assert!(body.contains("User-agent: *"));
    assert_eq!(
        body.matches("Disallow: /").count(),
        AI_CRAWLERS.len() + 1,
        "every declared agent needs its own Disallow"
    );
}

#[test]
fn the_console_is_never_offered_for_indexing() {
    let body = robots_body();
    assert!(
        !body.contains("Allow:"),
        "nothing here is public, so there is no allowance to grant"
    );
}
