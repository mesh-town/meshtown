use std::io;

use super::auth_plan::*;
use super::command::{prompt, ElevateError};

const EXE: &str = r#"/tmp/it's "x" $(id)/meshtown"#;

fn argv() -> Vec<String> {
    vec!["--name".to_string(), "a b".to_string()]
}

fn os_text(e: ElevateError) -> String {
    match e {
        ElevateError::Os(e) => e.to_string(),
        other => panic!("expected Os, got {other:?}"),
    }
}

#[test]
fn plan_passes_words_as_separate_arguments() {
    let plan = auth_plan(EXE, &argv(), false);
    assert_eq!(plan.program.to_str(), Some("/bin/sh"));
    assert_eq!(plan.args[0], "-c");
    assert_eq!(&plan.args[2..], ["sh", EXE, "--name", "a b"]);
    assert!(!plan.args[1].contains("meshtown"));
    assert!(!plan.args[1].contains("a b"));
}

#[test]
fn scripts_detach_or_wait() {
    let detached = auth_plan(EXE, &[], false).args[1].clone();
    assert!(detached.ends_with(" &"));
    assert!(detached.contains("/dev/null"));
    let waiting = auth_plan(EXE, &[], true).args[1].clone();
    assert!(!waiting.contains(" &"));
    assert!(!waiting.contains("/dev/null"));
    assert!(waiting.contains("exit"));
}

#[test]
fn cstrings_reject_nul() {
    let bad = auth_plan("/tmp/a\0b", &[], false);
    match auth_cstrings(&bad) {
        Err(ElevateError::Os(e)) => assert_eq!(e.kind(), io::ErrorKind::InvalidInput),
        other => panic!("expected Os, got {other:?}"),
    }
    let good = auth_plan(EXE, &argv(), true);
    assert_eq!(auth_cstrings(&good).unwrap().len(), good.args.len());
}

#[test]
fn canceled_status_is_refused() {
    assert!(matches!(auth_status(-60006), ElevateError::Refused));
}

#[test]
fn denied_status_is_not_accepted() {
    assert!(matches!(auth_status(-60005), ElevateError::NotAccepted));
}

#[test]
fn other_status_is_os_with_number() {
    assert!(os_text(auth_status(-60007)).contains("-60007"));
}

#[test]
fn wait_result_zero_is_ok() {
    assert!(auth_wait_result("exit 0\n").is_ok());
    assert!(auth_wait_result("noise\nexit 0\n").is_ok());
}

#[test]
fn wait_result_failure_keeps_output() {
    let boom = auth_wait_result("boom\nexit 1\n").unwrap_err();
    assert!(os_text(boom).contains("boom"));
    let code = auth_wait_result("exit 3\n").unwrap_err();
    assert!(os_text(code).contains('3'));
}

#[test]
fn wait_result_without_exit_line_is_error() {
    assert!(matches!(auth_wait_result(""), Err(ElevateError::Os(_))));
    assert!(matches!(
        auth_wait_result("boom\n"),
        Err(ElevateError::Os(_))
    ));
}

#[test]
fn prompt_keeps_the_text() {
    assert!(prompt(false).contains("Mesh Town wants to make changes to its VPN service."));
    assert!(prompt(true).contains("was updated"));
}
