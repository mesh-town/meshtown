//! Tests of the refusal text from the node (`api_error.rs`).

use super::*;

#[test]
fn api_error_text_uses_message() {
    let e = ApiError::from_reply(
        409,
        r#"{"error":"not_admin","message":"only admins can do this"}"#,
    );
    assert_eq!(e.code, "not_admin");
    let text = e.to_string();
    assert!(text.starts_with("only admins can do this. "), "{text}");
    assert!(text.contains("admin of this town"), "{text}");
}

#[test]
fn api_error_without_message_names_status() {
    let e = ApiError::from_reply(500, "not json");
    assert_eq!(e.to_string(), "Mesh Town answered HTTP 500.");
    assert!(e.body.is_null());
}

#[test]
fn refusal_advice_names_next_step() {
    for code in [
        "not_admin",
        "self_target",
        "creator",
        "last_admin",
        "network_deleted",
        "no_effect",
        "too_many_nets",
    ] {
        let advice = refusal_advice(code).unwrap_or_default();
        assert!(
            advice.ends_with('.') && advice.len() > 10,
            "{code}: {advice}"
        );
    }
    assert!(refusal_advice("creator")
        .unwrap_or_default()
        .contains("member list"));
    assert!(refusal_advice("last_admin")
        .unwrap_or_default()
        .contains("member admin"));
}

#[test]
fn unknown_code_has_no_advice() {
    assert!(refusal_advice("something_new").is_none());
    let e = ApiError::from_reply(418, r#"{"error":"something_new","message":"teapot."}"#);
    assert_eq!(e.to_string(), "teapot.");
}

#[test]
fn unauthorized_tells_who_to_run_as() {
    let e = ApiError::from_reply(401, r#"{"message":"unauthorized"}"#);
    assert!(e.to_string().contains("--config"), "{e}");
}

#[test]
fn advice_401_with_config_given() {
    let e = ApiError::from_reply(401, r#"{"message":"unauthorized"}"#).with_config_given(true);
    let text = e.to_string();
    assert!(
        text.contains("points at the settings of the running Mesh Town"),
        "{text}"
    );
    assert!(!text.contains("or pass --config"), "{text}");
}

#[test]
fn no_town_advises_create_and_join() {
    let advice = refusal_advice("no_town").unwrap_or_default();
    assert!(advice.contains("town create"), "{advice}");
    assert!(advice.contains(" join "), "{advice}");
    assert_eq!(
        refusal_advice("busy").as_deref(),
        Some("Try again in a moment.")
    );
}
