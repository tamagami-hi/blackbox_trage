use super::*;

#[test]
fn each_answer_leads_with_its_outcome_and_escapes_what_it_quotes() {
    assert_eq!(
        done("live trading is on"),
        "✅ <b>Done</b> · live trading is on"
    );
    assert_eq!(
        unchanged("the website was already master"),
        "☑️ The website was already master"
    );
    assert_eq!(
        refused("the code <123> is wrong"),
        "⛔ <b>Refused</b> · the code &lt;123&gt; is wrong"
    );
}
