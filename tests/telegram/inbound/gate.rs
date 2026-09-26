use super::*;
use crate::telegram::inbound::command::Action;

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
        decide(AUTHORITY, stranger, "/live off"),
        Verdict::Ignore(Stranger::User)
    );
    let anonymous = Sender {
        chat_id: CHAT,
        user_id: None,
    };
    assert_eq!(
        decide(AUTHORITY, anonymous, "/kill"),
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
        decide(AUTHORITY, elsewhere, "/live on 123456"),
        Verdict::Ignore(Stranger::Chat)
    );
}

#[test]
fn the_operator_is_always_authoritative_whatever_the_website_is_doing() {
    for (text, action) in [
        ("/live off", Action::LiveOff),
        ("/live on 123456", Action::LiveOn),
        ("/engine off", Action::EngineOff),
        ("/kill", Action::Kill),
        ("/unkill 123456", Action::Unkill),
        ("/deactivate live", Action::Deactivate),
        ("/activate live 123456", Action::Activate),
        ("/master 123456", Action::Master),
        ("/spectator", Action::Spectator),
        ("/status", Action::Status),
    ] {
        assert!(
            acts(&decide(AUTHORITY, OPERATOR_IN_CHAT, text), action),
            "{text}"
        );
    }
}

#[test]
fn plain_chatter_gets_no_reply_and_nonsense_gets_the_help() {
    assert_eq!(
        decide(AUTHORITY, OPERATOR_IN_CHAT, "good morning"),
        Verdict::Silent
    );
    assert_eq!(
        decide(AUTHORITY, OPERATOR_IN_CHAT, "/control off"),
        Verdict::Reply(command::help()),
        "the retired /control command is not understood"
    );
}
