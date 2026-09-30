use super::*;

#[test]
fn text_is_escaped_so_telegram_never_reads_it_as_markup() {
    assert_eq!(
        escape("net < 0 & rising > 5"),
        "net &lt; 0 &amp; rising &gt; 5"
    );
}

#[test]
fn plain_strips_the_markup_and_restores_what_was_escaped() {
    let html = format!(
        "<b>{}</b>\n<blockquote expandable>x</blockquote>",
        escape("a < b & c")
    );
    assert_eq!(plain(&html), "a < b & c\nx");
}

#[test]
fn an_escaped_ampersand_is_restored_once() {
    assert_eq!(plain(&escape("&lt;")), "&lt;");
}

#[test]
fn only_the_first_letter_is_raised() {
    assert_eq!(
        capitalised("the Dhan login failed"),
        "The Dhan login failed"
    );
    assert_eq!(capitalised(""), "");
}
