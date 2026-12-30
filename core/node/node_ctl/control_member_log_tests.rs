use super::*;

fn parts(e: LogDialError) -> (&'static str, String) {
    match refusal(e) {
        MemberError::Refused { code, message } => (code, message),
        other => panic!("not a refusal: {other:?}"),
    }
}

#[test]
fn each_failure_has_its_code_and_text() {
    let cases = [
        (
            LogDialError::Offline,
            "member_offline",
            "This member is not online",
        ),
        (
            LogDialError::DeniedByMe,
            "denied_by_me",
            "This computer does not accept this member",
        ),
        (
            LogDialError::DeniedByMember,
            "denied_by_member",
            "This member does not accept this computer",
        ),
        (
            LogDialError::Closed,
            "log_closed",
            "This member does not let you read the log",
        ),
        (
            LogDialError::Busy,
            "log_busy",
            "That device already sends its log to a member",
        ),
        (
            LogDialError::Empty,
            "log_empty",
            "That device has no log to send",
        ),
        (
            LogDialError::Unsupported,
            "log_unsupported",
            "That device cannot send its log",
        ),
        (
            LogDialError::Failed("boom".to_string()),
            "log_failed",
            "The log did not arrive: boom",
        ),
    ];
    for (error, code, text) in cases {
        assert_eq!(parts(error), (code, text.to_string()));
    }
}
