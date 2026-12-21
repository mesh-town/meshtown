use super::*;

// ==============================================================================================
// classify_* (6)
// ==============================================================================================

#[test]
fn classify_202_is_accepted() {
    assert!(matches!(reply_from_response(202, b""), Reply::Accepted));
}

#[test]
fn classify_401_is_unauthorized() {
    let body = br#"{"error":"bad_token","message":"no token"}"#;
    assert!(matches!(
        reply_from_response(401, body),
        Reply::Unauthorized
    ));
}

#[test]
fn classify_503_stopping_is_stopping() {
    let body = br#"{"error":"stopping","message":"node is stopping"}"#;
    assert!(matches!(reply_from_response(503, body), Reply::Stopping));
}

#[test]
fn classify_503_other_is_other() {
    let body = br#"{"error":"bind_failed","message":"port busy"}"#;
    assert!(matches!(
        reply_from_response(503, body),
        Reply::OtherStatus(503)
    ));
}

#[test]
fn classify_403_is_other() {
    let body = br#"{"error":"bad_host","message":"wrong Host"}"#;
    assert!(matches!(
        reply_from_response(403, body),
        Reply::OtherStatus(403)
    ));
}

#[test]
fn classify_200_non_json_is_other() {
    assert!(matches!(
        reply_from_response(200, b"not json"),
        Reply::OtherStatus(200)
    ));
}

#[test]
fn classify_503_non_object_error_is_other() {
    assert!(matches!(
        reply_from_response(503, br#"["stopping"]"#),
        Reply::OtherStatus(503)
    ));
    assert!(matches!(
        reply_from_response(503, br#"{"error": 5}"#),
        Reply::OtherStatus(503)
    ));
}

mod conflict {
    use super::*;

    #[test]
    fn classify_409_not_admin_is_not_admin() {
        let body = br#"{"error":"not_admin","message":"only admins can do this"}"#;

        assert!(matches!(reply_from_response(409, body), Reply::NotAdmin));
    }

    #[test]
    fn no_town_409_keeps_node_message() {
        let body = br#"{"error":"no_town","message":"you haven't joined a town yet"}"#;

        match reply_from_response(409, body) {
            Reply::Busy(text) => assert_eq!(text, "you haven't joined a town yet"),
            other => panic!("expected Busy, got {other:?}"),
        }
    }

    #[test]
    fn busy_409_keeps_node_message() {
        let body = br#"{"error":"busy","message":"you haven't joined a town yet"}"#;

        match reply_from_response(409, body) {
            Reply::Busy(text) => assert_eq!(text, "you haven't joined a town yet"),
            other => panic!("expected Busy, got {other:?}"),
        }
    }

    #[test]
    fn classify_409_without_body_is_other() {
        assert!(matches!(
            reply_from_response(409, b""),
            Reply::OtherStatus(409)
        ));
    }

    #[test]
    fn classify_409_with_another_code_is_other() {
        let body = br#"{"error":"last_admin","message":"x"}"#;

        assert!(matches!(
            reply_from_response(409, body),
            Reply::OtherStatus(409)
        ));
    }

    #[test]
    fn classify_409_with_a_body_that_is_not_json_is_other() {
        assert!(matches!(
            reply_from_response(409, b"busy"),
            Reply::OtherStatus(409)
        ));
        assert!(matches!(
            reply_from_response(409, br#"{"error":5}"#),
            Reply::OtherStatus(409)
        ));
    }

    #[test]
    fn classify_not_admin_code_on_another_status_is_other() {
        let body = br#"{"error":"not_admin"}"#;

        assert!(matches!(
            reply_from_response(403, body),
            Reply::OtherStatus(403)
        ));
    }
}
