use serde_json::json;

use super::*;

const SOON: Duration = Duration::from_secs(1);
const LATE: Duration = Duration::from_secs(4);

fn block(status: &str) -> Value {
    json!({"status": status, "error": null})
}

fn failed(why: &str) -> Value {
    json!({"status": "error", "error": why})
}

#[test]
fn on_is_success() {
    assert_eq!(look(Goal::On, &block("on"), SOON, false), Look::Done);
    assert_eq!(look(Goal::On, &block("starting"), SOON, true), Look::Keep);
}

#[test]
fn old_error_waits() {
    assert_eq!(look(Goal::On, &failed("old"), SOON, false), Look::Keep);
}

#[test]
fn error_after_change_fails() {
    let found = look(Goal::On, &failed("no tun"), SOON, true);
    assert_eq!(found, Look::Fail("The VPN failed: no tun".to_string()));
}

#[test]
fn old_error_fails_after_grace() {
    assert!(matches!(
        look(Goal::On, &failed("old"), LATE, false),
        Look::Fail(_)
    ));
}

#[test]
fn needs_repair_fails() {
    assert_eq!(
        look(Goal::On, &block("needs_repair"), SOON, false),
        Look::Keep
    );
    let Look::Fail(text) = look(Goal::On, &block("needs_repair"), SOON, true) else {
        panic!("no failure");
    };
    assert!(text.contains("repair"), "{text}");
}

#[test]
fn timeout_says_still_starting() {
    let late = START_TIMEOUT + SOON;
    assert_eq!(
        look(Goal::On, &block("starting"), late, true),
        Look::TimedOut
    );
    assert!(timeout_text(Goal::On).contains("still starting"));
    assert!(timeout_text(Goal::On).contains("vpn status"));
}

#[test]
fn off_is_success() {
    assert_eq!(look(Goal::Off, &block("off"), SOON, false), Look::Done);
    assert_eq!(look(Goal::Off, &json!(null), SOON, false), Look::Done);
    assert_eq!(look(Goal::Off, &block("on"), SOON, false), Look::Keep);
}

#[test]
fn off_old_error_waits() {
    assert_eq!(look(Goal::Off, &failed("old"), SOON, false), Look::Keep);
}

#[test]
fn off_error_after_change_fails() {
    assert!(matches!(
        look(Goal::Off, &failed("x"), SOON, true),
        Look::Fail(_)
    ));
}

#[test]
fn off_old_error_fails_after_grace() {
    assert!(matches!(
        look(Goal::Off, &failed("x"), LATE, false),
        Look::Fail(_)
    ));
}

#[test]
fn off_needs_repair_fails() {
    assert!(matches!(
        look(Goal::Off, &block("needs_repair"), SOON, true),
        Look::Fail(_)
    ));
}

#[test]
fn off_timeout_says_still_stopping() {
    let late = START_TIMEOUT + SOON;
    assert_eq!(look(Goal::Off, &block("on"), late, true), Look::TimedOut);
    assert!(timeout_text(Goal::Off).contains("still stopping"));
}
