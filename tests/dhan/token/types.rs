use super::*;

#[test]
fn a_token_is_nonempty_printable_ascii_without_whitespace() {
    assert!(is_valid_token("eyJ.a.b"));
    for bad in ["", " ", "eyJ a", "eyJ\n", "tökén"] {
        assert!(!is_valid_token(bad), "{bad:?}");
    }
}
