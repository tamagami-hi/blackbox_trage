use super::*;

fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

#[test]
fn twenty_messages_go_a_second_apart_and_the_twenty_first_waits_out_the_minute() {
    let start = Instant::now();
    let mut window = Window::default();

    assert_eq!(window.take(at(start, 0)), None);
    assert_eq!(
        window.take(at(start, 400)),
        Some(Duration::from_millis(600)),
        "one chat takes at most one message a second"
    );
    for second in 1..20 {
        assert_eq!(
            window.take(at(start, second * 1_000)),
            None,
            "message {second}"
        );
    }
    assert_eq!(window.used(at(start, 19_000)), 20);
    assert_eq!(
        window.take(at(start, 20_000)),
        Some(Duration::from_secs(40)),
        "a group takes twenty a minute, so the next waits for the first to age out"
    );
    assert_eq!(window.take(at(start, 60_000)), None);
    assert_eq!(window.used(at(start, 60_000)), 20);
    assert_eq!(window.used(at(start, 200_000)), 0);
}
