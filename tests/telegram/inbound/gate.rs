use super::*;

const CHAT: i64 = -1_001_234;
const OPERATOR: i64 = 42;

const AUTHORITY: Authority = Authority {
    chat_id: CHAT,
    operator_id: OPERATOR,
};

const OPERATOR_IN_CHAT: Sender = Sender {
    chat_id: CHAT,
    user_id: Some(OPERATOR),
};

const MASTER: Standing = Standing {
    control: true,
    master: true,
};

const SPECTATING: Standing = Standing {
    control: true,
    master: false,
};

const CONTROL_OFF_MASTER: Standing = Standing {
    control: false,
    master: true,
};

fn acts(verdict: &Verdict, action: Action) -> bool {
    matches!(verdict, Verdict::Act(request) if request.action == action)
}

#[test]
fn a_command_from_the_right_chat_but_another_user_is_ignored() {
    let stranger = Sender {
        chat_id: CHAT,
        user_id: Some(OPERATOR + 1),
    };
    assert_eq!(
        decide(AUTHORITY, stranger, "/live off", MASTER),
        Verdict::Ignore(Stranger::User)
    );
    let anonymous = Sender {
        chat_id: CHAT,
        user_id: None,
    };
    assert_eq!(
        decide(AUTHORITY, anonymous, "/kill", MASTER),
        Verdict::Ignore(Stranger::User),
        "a message with no sender, such as a channel post, is not the operator"
    );
}

#[test]
fn a_command_from_the_operator_in_another_chat_is_ignored() {
    let elsewhere = Sender {
        chat_id: CHAT + 1,
        user_id: Some(OPERATOR),
    };
    assert_eq!(
        decide(AUTHORITY, elsewhere, "/live on 123456", MASTER),
        Verdict::Ignore(Stranger::Chat)
    );
}

#[test]
fn spectator_refuses_every_state_change_even_with_a_code() {
    for text in [
        "/live on 123456",
        "/live off",
        "/engine off",
        "/kill",
        "/deactivate live",
    ] {
        assert_eq!(
            decide(AUTHORITY, OPERATOR_IN_CHAT, text, SPECTATING),
            Verdict::Reply(SPECTATOR.to_owned()),
            "{text}"
        );
    }
}

#[test]
fn spectator_can_still_take_master_give_it_up_and_ask_for_status() {
    assert!(acts(
        &decide(AUTHORITY, OPERATOR_IN_CHAT, "/master 123456", SPECTATING),
        Action::Master
    ));
    assert!(acts(
        &decide(AUTHORITY, OPERATOR_IN_CHAT, "/spectator", SPECTATING),
        Action::Spectator
    ));
    assert!(acts(
        &decide(AUTHORITY, OPERATOR_IN_CHAT, "/status", SPECTATING),
        Action::Status
    ));
}

#[test]
fn with_telegram_control_off_only_status_is_answered_and_master_cannot_bypass_it() {
    assert!(acts(
        &decide(AUTHORITY, OPERATOR_IN_CHAT, "/status", CONTROL_OFF_MASTER),
        Action::Status
    ));
    for text in [
        "/master 123456",
        "/live off",
        "/kill",
        "/spectator",
        "/control off",
    ] {
        assert_eq!(
            decide(AUTHORITY, OPERATOR_IN_CHAT, text, CONTROL_OFF_MASTER),
            Verdict::Reply(CONTROL_OFF.to_owned()),
            "{text}"
        );
    }
}

#[test]
fn master_is_obeyed_for_risk_removing_commands_without_a_code() {
    for (text, action) in [
        ("/live off", Action::LiveOff),
        ("/engine off", Action::EngineOff),
        ("/kill", Action::Kill),
        ("/deactivate live", Action::Deactivate),
        ("/control off", Action::ControlOff),
    ] {
        assert!(
            acts(&decide(AUTHORITY, OPERATOR_IN_CHAT, text, MASTER), action),
            "{text}"
        );
    }
}

#[test]
fn plain_chatter_gets_no_reply_and_nonsense_gets_the_help() {
    assert_eq!(
        decide(AUTHORITY, OPERATOR_IN_CHAT, "good morning", MASTER),
        Verdict::Silent
    );
    assert_eq!(
        decide(AUTHORITY, OPERATOR_IN_CHAT, "/launch", MASTER),
        Verdict::Reply(command::help())
    );
}
