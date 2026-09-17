use super::*;

#[test]
fn a_message_is_clamped_to_the_telegram_limit() {
    let short = "feed disconnected";
    assert_eq!(clamp(short), short);

    let long = "x".repeat(MAX_MESSAGE_CHARS + 500);
    let clamped = clamp(&long);
    assert!(
        clamped.chars().count() <= MAX_MESSAGE_CHARS,
        "Telegram refuses anything over {MAX_MESSAGE_CHARS} characters, so a long \
         diagnostic must be trimmed rather than dropped"
    );
    assert!(clamped.ends_with("..."));
}

#[test]
fn clamping_never_splits_a_multibyte_character() {
    let text = "क".repeat(MAX_MESSAGE_CHARS + 10);
    let clamped = clamp(&text);
    assert!(clamped.chars().count() <= MAX_MESSAGE_CHARS);
}

#[test]
fn a_problem_is_marked_so_it_reads_differently_on_a_phone() {
    assert_eq!(Severity::Info.prefix(), "");
    assert_eq!(Severity::Problem.prefix(), "PROBLEM ");
}
