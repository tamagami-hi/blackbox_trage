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
