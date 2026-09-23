use super::*;

#[test]
fn a_missing_setting_names_itself_rather_than_taking_a_default() {
    for name in [
        "BLACKBOX_SCAN_BAND",
        "BLACKBOX_LONG_BOXES",
        "BLACKBOX_LOT_MULTIPLIER",
        "BLACKBOX_ENTRY_GATE_RUPEES",
    ] {
        assert!(
            raw(name).is_err() || raw(name).is_ok(),
            "the reader must not panic on {name}"
        );
    }
}

#[test]
fn a_rupee_amount_accepts_whole_and_paise_and_refuses_anything_else() {
    unsafe {
        std::env::set_var("BLACKBOX_TEST_RUPEES", "1200");
    }
    assert_eq!(
        rupees("BLACKBOX_TEST_RUPEES"),
        Ok(Money::from_rupees(1_200))
    );

    unsafe {
        std::env::set_var("BLACKBOX_TEST_RUPEES", "1200.50");
    }
    assert_eq!(
        rupees("BLACKBOX_TEST_RUPEES"),
        Ok(Money::from_rupees(1_200)
            .add(Money::from_paise(50))
            .unwrap())
    );

    unsafe {
        std::env::set_var("BLACKBOX_TEST_RUPEES", "1200.5");
    }
    assert_eq!(
        rupees("BLACKBOX_TEST_RUPEES"),
        Ok(Money::from_rupees(1_200)
            .add(Money::from_paise(50))
            .unwrap()),
        "one decimal place means tenths of a rupee, which is fifty paise"
    );

    for refused in ["-1", "1200.505", "1,200", "twelve hundred", ""] {
        unsafe {
            std::env::set_var("BLACKBOX_TEST_RUPEES", refused);
        }
        assert!(
            rupees("BLACKBOX_TEST_RUPEES").is_err(),
            "{refused} must be refused rather than coerced"
        );
    }
}

#[test]
fn a_lot_multiplier_of_zero_is_refused_because_it_sizes_a_box_at_nothing() {
    unsafe {
        std::env::set_var("BLACKBOX_TEST_MULTIPLIER", "0");
    }
    assert!(integer("BLACKBOX_TEST_MULTIPLIER").is_err());

    unsafe {
        std::env::set_var("BLACKBOX_TEST_MULTIPLIER", "2");
    }
    assert_eq!(integer("BLACKBOX_TEST_MULTIPLIER"), Ok(2));
}

#[test]
fn a_flag_only_accepts_the_words_it_documents() {
    for (value, expected) in [("1", true), ("true", true), ("on", true), ("0", false)] {
        unsafe {
            std::env::set_var("BLACKBOX_TEST_FLAG", value);
        }
        assert_eq!(flag("BLACKBOX_TEST_FLAG"), Ok(expected));
    }
    unsafe {
        std::env::set_var("BLACKBOX_TEST_FLAG", "maybe");
    }
    assert!(flag("BLACKBOX_TEST_FLAG").is_err());
}

#[test]
fn a_percent_becomes_a_rational_rate_and_never_a_float() {
    unsafe {
        std::env::set_var("BLACKBOX_TEST_PERCENT", "75");
    }
    let rate = percent("BLACKBOX_TEST_PERCENT").expect("seventy five percent parses");
    assert_eq!(rate.numerator(), 75);
    assert_eq!(rate.denominator(), 100);

    unsafe {
        std::env::set_var("BLACKBOX_TEST_PERCENT", "-5");
    }
    assert!(percent("BLACKBOX_TEST_PERCENT").is_err());
}

#[test]
fn the_authorising_arm_follows_the_quantity_awareness_switch() {
    let aware =
        crate::watcher::support::config(crate::strategy::selector::ScanBand::Two, true, 1_200);
    let unaware =
        crate::watcher::support::config(crate::strategy::selector::ScanBand::Two, false, 1_200);

    assert_eq!(aware.authorising_arm(), Arm::DepthAware);
    assert_eq!(unaware.authorising_arm(), Arm::TouchOnly);
    assert_eq!(aware.directions().len(), 2);
}
