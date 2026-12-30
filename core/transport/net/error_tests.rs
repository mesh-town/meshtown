//! The text of an error and whether it says that the member answered.

use super::*;

fn no_path(answered: bool) -> NetError {
    let text = "no path (the outcome)".to_string();
    NetError::NoPath { text, answered }
}

#[test]
fn no_path_keeps_its_text() {
    for answered in [true, false] {
        let text = "no path (the outcome)";
        assert_eq!(no_path(answered).to_string(), text);
        let wrapped = no_path(answered).into_anyhow();
        assert_eq!(format!("{wrapped}"), text);
        assert_eq!(format!("{wrapped:#}"), text);
    }
}

#[test]
fn only_an_answered_no_path_says_that_the_member_answered() {
    assert!(no_path(true).member_answered());
    let others = [
        no_path(false),
        NetError::NoRoute,
        NetError::Timeout,
        NetError::Refused,
        NetError::Closed,
        NetError::Io(std::io::Error::other("cut")),
        NetError::Other(anyhow::anyhow!("other")),
    ];
    for error in others {
        assert!(!error.member_answered(), "{error:?}");
    }
}
