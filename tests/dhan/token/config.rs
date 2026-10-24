use super::*;

const SEED: &str = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";

#[test]
fn the_service_is_https_and_a_host_under_beonedge_only() {
    let checked = |url| Service::checked(url, "id.access", "secret");
    assert_eq!(
        checked("https://login.beonedge.in/").unwrap().url,
        "https://login.beonedge.in"
    );
    for wrong in [
        "http://login.beonedge.in",
        "https://login.beonedge.in/api/v1/token",
        "https://login.beonedge.in?x=1",
        "https://user@login.beonedge.in",
        "https://login.beonedge.in:8443",
        "https://login.beonedge.in.example.com",
        "https://beonedge.in.attacker.net",
        "https://",
    ] {
        assert!(checked(wrong).is_err(), "{wrong} must be refused");
    }
    assert!(Service::checked("https://login.beonedge.in", "", "secret").is_err());
    assert!(Service::checked("https://login.beonedge.in", "id", "has space").is_err());
}

#[test]
fn an_account_needs_an_alphanumeric_client_and_a_ten_byte_base32_seed() {
    let seeded = Seeded::checked("1100000001", SEED).unwrap();
    assert_eq!(seeded.seed.len(), 20);
    assert!(Seeded::checked("11-00", SEED).is_err());
    assert!(Seeded::checked("", SEED).is_err());
    assert!(
        Seeded::checked("1100000001", "JBSWY3DP").is_err(),
        "five bytes is too short a seed"
    );
}

#[test]
fn a_bad_seed_is_reported_without_any_of_it() {
    let secret = "JBSWY3DPEHPK3PXP!SECRETPART";
    let error = Seeded::checked("1100000001", secret)
        .err()
        .expect("not base32");
    let reported = format!("{error:#}");
    assert!(reported.contains("DHAN_TOKEN_API_SEED"), "{reported}");
    assert!(!reported.contains('!'), "{reported}");
    assert!(!reported.contains("SECRET"), "{reported}");
}

fn lookup_of(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    let held: std::collections::HashMap<&str, &str> = pairs.iter().copied().collect();
    move |name: &str| held.get(name).map(|value| (*value).to_owned())
}

const COMPLETE: [(&str, &str); 5] = [
    ("BROKER_LOGIN_URL", "https://login.beonedge.in"),
    ("BROKER_LOGIN_CF_CLIENT_ID", "engine.access"),
    ("BROKER_LOGIN_CF_CLIENT_SECRET", "cf-secret"),
    ("DHAN_CLIENT_ID", "1100000001"),
    ("DHAN_TOKEN_API_SEED", SEED),
];

#[test]
fn a_complete_configuration_reports_nothing_at_start() {
    assert!(problems(&lookup_of(&COMPLETE)).is_empty());
}

#[test]
fn every_missing_or_empty_value_is_named_at_start_and_none_is_shown() {
    let missing = problems(&lookup_of(&[]));
    assert_eq!(
        missing.len(),
        2,
        "the service and the account are both reported: {missing:?}"
    );
    assert!(missing[0].contains("BROKER_LOGIN_URL"), "{missing:?}");
    assert!(missing[1].contains("DHAN_CLIENT_ID"), "{missing:?}");

    let mut empty = COMPLETE;
    empty[2] = ("BROKER_LOGIN_CF_CLIENT_SECRET", "");
    empty[4] = ("DHAN_TOKEN_API_SEED", "");
    let found = problems(&lookup_of(&empty));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].contains("BROKER_LOGIN_CF_CLIENT_SECRET"),
        "{found:?}"
    );
    assert!(found[1].contains("DHAN_TOKEN_API_SEED"), "{found:?}");

    let joined = problems(&lookup_of(&[
        ("BROKER_LOGIN_URL", "https://login.beonedge.in"),
        ("BROKER_LOGIN_CF_CLIENT_ID", "engine.access"),
        ("BROKER_LOGIN_CF_CLIENT_SECRET", "cf secret with spaces"),
        ("DHAN_CLIENT_ID", "1100000001"),
        ("DHAN_TOKEN_API_SEED", "NOT!BASE32SECRETVALUE"),
    ]))
    .join(" ");
    assert!(!joined.contains("cf secret with spaces"), "{joined}");
    assert!(!joined.contains("SECRETVALUE"), "{joined}");
}
