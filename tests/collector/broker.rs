use super::*;

const AT_MS: i64 = 1_790_000_000_000;

#[test]
fn each_message_is_kept_as_received_in_its_day_file() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let raw = r#"{"Type":"order_alert","Data":{"orderNo":"1"}}"#;
    append(root.path(), raw, AT_MS).expect("the first message is kept");
    append(root.path(), "not json at all", AT_MS + 1).expect("an unreadable one is kept too");

    let day = clock::iso_date(clock::ist_day_number(AT_MS / 1_000));
    let kept = fs::read_to_string(file_of(root.path(), &day)).expect("the day file exists");
    let lines: Vec<serde_json::Value> = kept
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line is a record"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["body"], raw);
    assert_eq!(lines[0]["source"], ORDER_STREAM);
    assert_eq!(lines[0]["received_at_ms"], AT_MS);
    assert_eq!(lines[1]["body"], "not json at all");
}
