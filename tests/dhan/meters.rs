use super::*;

#[test]
fn a_window_must_leave_the_critical_class_room_that_background_cannot_take() {
    assert!(Window::new(10, None, None, None, 9).is_some());
    assert!(
        Window::new(10, None, None, None, 10).is_none(),
        "background equal to the ceiling leaves an order nothing reserved"
    );
    assert!(Window::new(10, None, None, None, 11).is_none());
    assert!(Window::new(0, None, None, None, 0).is_none());
}

#[test]
fn the_quote_window_carries_the_guard_and_no_other_window_does() {
    let ceilings = Ceilings::documented().expect("the documented ceilings are consistent");
    assert_eq!(
        ceilings.window(Bucket::Quote).second(),
        Duration::from_millis(1_200),
        "Dhan counts a quote when it reaches it, so the window is guarded"
    );
    for bucket in [Bucket::Order, Bucket::Data, Bucket::NonTrading] {
        assert_eq!(
            ceilings.window(bucket).second(),
            Duration::from_secs(1),
            "{} must keep the plain second",
            bucket.label()
        );
    }
}

#[test]
fn only_the_quote_category_reserves_no_background_share() {
    let ceilings = Ceilings::documented().expect("the documented ceilings are consistent");
    assert!(ceilings.reserves_none(Bucket::Quote));
    for bucket in [Bucket::Order, Bucket::Data, Bucket::NonTrading] {
        assert!(!ceilings.reserves_none(bucket), "{}", bucket.label());
    }
}
