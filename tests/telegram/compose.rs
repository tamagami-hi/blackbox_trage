use super::*;

fn within_limit(parts: &[String]) {
    for part in parts {
        assert!(
            visible(part) <= MAX_MESSAGE_CHARS,
            "{} is over the {MAX_MESSAGE_CHARS} a message holds",
            visible(part)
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
fn markup_is_not_counted_so_a_full_message_goes_whole() {
    let text = format!("<b>{}</b>", "x".repeat(MAX_MESSAGE_CHARS));
    assert_eq!(visible(&text), MAX_MESSAGE_CHARS);
    assert_eq!(parts(&text), vec![text.clone()]);
    let over = format!("<b>{}</b>", "x".repeat(MAX_MESSAGE_CHARS + 1));
    assert!(parts(&over).len() > 1);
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
    assert!(parts[0].starts_with(&format!("<i>(1 of {})</i>\n", parts.len())));
    let delivered: Vec<&str> = parts.iter().flat_map(|part| part.lines().skip(1)).collect();
    assert_eq!(delivered, lines, "a split must not cut or lose a line");
}

#[test]
fn a_split_never_falls_inside_a_tag() {
    let quoted = format!(
        "<blockquote expandable>{}</blockquote>",
        vec!["a quoted line"; 40].join("\n")
    );
    let text = format!("{}\n{quoted}", "y".repeat(MAX_MESSAGE_CHARS - 100));
    let parts = parts(&text);

    assert_eq!(parts.len(), 2);
    within_limit(&parts);
    assert!(
        parts[1].contains(&quoted),
        "the quote moves whole to the next part"
    );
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
fn a_cut_line_loses_its_markup_but_never_an_escaped_character() {
    let text = format!("<b>{}</b>", escape(&"<&>".repeat(MAX_MESSAGE_CHARS)));
    let parts = parts(&text);
    within_limit(&parts);
    let rejoined: String = parts
        .iter()
        .flat_map(|part| part.lines().skip(1))
        .map(plain)
        .collect();
    assert_eq!(rejoined, "<&>".repeat(MAX_MESSAGE_CHARS));
}

#[test]
fn a_burst_is_merged_up_to_the_limit_counting_only_what_shows() {
    let long = format!("<b>{}</b>", "x".repeat(MAX_MESSAGE_CHARS - 10));
    let mut queue: VecDeque<String> = ["first", "second", long.as_str(), "<i>fourth</i>"]
        .into_iter()
        .map(str::to_owned)
        .collect();

    assert_eq!(coalesce(&mut queue).as_deref(), Some("first\n\nsecond"));
    assert_eq!(
        coalesce(&mut queue),
        Some(format!("{long}\n\n<i>fourth</i>")),
        "the markup does not count, and a message is never split across two batches"
    );
    assert_eq!(coalesce(&mut queue), None);
}
