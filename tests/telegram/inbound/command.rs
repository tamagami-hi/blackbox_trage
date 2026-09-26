use super::*;

fn request(action: Action, target: Option<Switch>, code: Option<&str>) -> Parsed {
    Parsed::Request(Request {
        action,
        target,
        code: code.map(str::to_owned),
    })
}

#[test]
fn every_documented_usage_parses_to_its_own_action() {
    for action in ACTIONS {
        let Parsed::Request(parsed) = parse(action.usage()) else {
            panic!("{} must parse", action.usage());
        };
        assert_eq!(parsed.action, action, "{}", action.usage());
        assert_eq!(
            parsed.code.is_some(),
            action.needs_code(),
            "{} carries a code exactly when the action needs one",
            action.usage()
        );
    }
}

#[test]
fn a_group_command_with_the_bot_suffix_and_any_case_parses() {
    assert_eq!(
        parse("/Live@blackbox_bot ON 123456"),
        request(Action::LiveOn, None, Some("123456"))
    );
    assert_eq!(
        parse("/status@blackbox_bot"),
        request(Action::Status, None, None)
    );
}

#[test]
fn a_risky_command_without_a_code_still_parses_so_the_guard_can_refuse_it() {
    assert_eq!(parse("/live on"), request(Action::LiveOn, None, None));
    assert_eq!(parse("/master"), request(Action::Master, None, None));
}

#[test]
fn malformed_codes_and_extra_words_are_unknown_not_guessed() {
    assert_eq!(
        parse("/live on 12345"),
        Parsed::Unknown,
        "five digits is not a code"
    );
    assert_eq!(parse("/live on 1234567"), Parsed::Unknown);
    assert_eq!(parse("/live on 12345a"), Parsed::Unknown);
    assert_eq!(parse("/live on 123456 now"), Parsed::Unknown);
    assert_eq!(
        parse("/live off 123456"),
        Parsed::Unknown,
        "a code on a command that removes risk is a mistake worth pointing out"
    );
    assert_eq!(parse("/live maybe"), Parsed::Unknown);
    assert_eq!(parse("/shutdown"), Parsed::Unknown);
}

#[test]
fn text_that_is_not_a_command_is_left_alone() {
    assert_eq!(parse("live on 123456"), Parsed::NotACommand);
    assert_eq!(parse(""), Parsed::NotACommand);
}

#[test]
fn activate_and_deactivate_name_their_switch_by_alias_or_key() {
    assert_eq!(
        parse("/deactivate live"),
        request(Action::Deactivate, Some(Switch::LiveTrading), None)
    );
    assert_eq!(
        parse("/deactivate live_trading"),
        request(Action::Deactivate, Some(Switch::LiveTrading), None)
    );
    assert_eq!(
        parse("/activate kill 123456"),
        request(Action::Activate, Some(Switch::Kill), Some("123456"))
    );
    assert_eq!(
        parse("/activate engine"),
        request(Action::Activate, Some(Switch::EngineRun), None)
    );
}

#[test]
fn retired_and_unknown_switch_names_are_refused() {
    assert_eq!(parse("/deactivate control"), Parsed::Unknown);
    assert_eq!(parse("/activate telegram_control 123456"), Parsed::Unknown);
    assert_eq!(parse("/deactivate console_master"), Parsed::Unknown);
    assert_eq!(parse("/control off"), Parsed::Unknown);
    assert_eq!(parse("/deactivate"), Parsed::Unknown);
    assert_eq!(parse("/deactivate live 123456"), Parsed::Unknown);
}
