use super::*;

fn within_limit(parts: &[String]) {
    for part in parts {
        assert!(
            length(part) <= MAX_MESSAGE_CHARS,
            "{} is over Telegram's {MAX_MESSAGE_CHARS}",
            length(part)
        );
    }
}

#[test]
fn a_short_message_goes_as_it_is() {
    assert_eq!(
        parts("feed disconnected"),
        vec!["feed disconnected".to_owned()]
    );
}

#[test]
fn a_long_message_is_split_on_lines_and_nothing_is_dropped() {
    let lines: Vec<String> = (0..400)
        .map(|at| format!("line {at:03} of an error chain that has to arrive whole"))
        .collect();
    let text = lines.join("\n");
    let parts = parts(&text);

    assert!(parts.len() > 1);
    within_limit(&parts);
    assert!(parts[0].starts_with(&format!("(1 of {})\n", parts.len())));
    let delivered: Vec<&str> = parts.iter().flat_map(|part| part.lines().skip(1)).collect();
    assert_eq!(delivered, lines, "a split must not cut or lose a line");
}

#[test]
fn a_line_longer_than_a_message_is_cut_on_characters_counted_as_telegram_counts_them() {
    let text = "😀".repeat(MAX_MESSAGE_CHARS);
    assert_eq!(
        length(&text),
        2 * MAX_MESSAGE_CHARS,
        "an emoji is two UTF-16 units"
    );
    let parts = parts(&text);
    within_limit(&parts);
    let rejoined: String = parts.iter().flat_map(|part| part.lines().skip(1)).collect();
    assert_eq!(rejoined, text);
}

#[test]
fn a_burst_is_merged_up_to_the_limit_and_the_rest_waits_in_order() {
    let long = "x".repeat(MAX_MESSAGE_CHARS - 10);
    let mut queue: VecDeque<String> = ["first", "second", long.as_str(), "fourth"]
        .into_iter()
        .map(str::to_owned)
        .collect();

    assert_eq!(coalesce(&mut queue).as_deref(), Some("first\n\nsecond"));
    assert_eq!(
        coalesce(&mut queue),
        Some(format!("{long}\n\nfourth")),
        "a message is never split across two batches"
    );
    assert_eq!(coalesce(&mut queue), None);
}
