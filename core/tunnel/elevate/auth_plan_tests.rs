use std::cell::Cell;
use std::io;

use super::auth_plan::*;
#[cfg(unix)]
use super::command::Plan;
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
    assert_eq!(&plan.args[..2], ["-p", "-c"]);
    assert_eq!(&plan.args[3..], ["sh", EXE, "--name", "a b"]);
    assert!(!plan.args[2].contains("meshtown"));
    assert!(!plan.args[2].contains("a b"));
}

#[test]
fn scripts_detach_or_wait() {
    let detached = auth_plan(EXE, &[], false).args[2].clone();
    assert!(detached.ends_with(" &"));
    assert!(detached.contains("/dev/null"));
    let waiting = auth_plan(EXE, &[], true).args[2].clone();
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

#[cfg(unix)]
fn run_plan(plan: &Plan) -> String {
    let out = std::process::Command::new(&plan.program)
        .args(&plan.args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[cfg(unix)]
#[test]
fn waiting_script_reports_the_real_code() {
    let args = ["-c".to_string(), "printf boom; exit 3".to_string()];
    let out = run_plan(&auth_plan("/bin/sh", &args, true));
    let text = os_text(auth_wait_result(&out).unwrap_err());
    assert_eq!(text, "boom");
    assert!(out.contains("boom\nexit 3"));
    assert!(auth_wait_result(&run_plan(&auth_plan("/usr/bin/true", &[], true))).is_ok());
}

#[cfg(unix)]
#[test]
fn scripts_keep_words_whole() {
    let words = ["a  b", "$(echo x)", "*"].map(String::from);
    let out = run_plan(&auth_plan("/bin/echo", &words, true));
    assert_eq!(out.lines().next(), Some("a  b $(echo x) *"));
    let detached = auth_plan(EXE, &[], false).args[2].clone();
    assert!(detached.contains(r#""$@""#));
}

#[test]
fn wait_result_takes_only_the_last_line() {
    assert!(auth_wait_result("exit 0\nexit 1\n").is_err());
    assert!(auth_wait_result("exit 1\nexit 0\n").is_ok());
}

#[test]
fn wait_result_keeps_the_end_of_long_output() {
    let long = format!("{}END\nexit 1\n", "x".repeat(2000));
    let text = os_text(auth_wait_result(&long).unwrap_err());
    assert_eq!(text.chars().count(), 500);
    assert!(text.ends_with("END"));
}

fn call(
    answer: Option<Result<String, ElevateError>>,
    wait: bool,
) -> (Result<(), ElevateError>, u32) {
    let fallbacks = Cell::new(0);
    let result = elevated(
        |_, _, _| answer,
        || {
            fallbacks.set(fallbacks.get() + 1);
            Ok(())
        },
        "/bin/x",
        &[],
        "text",
        wait,
    );
    (result, fallbacks.get())
}

#[test]
fn run_failure_output_is_error() {
    let (result, _) = call(Some(Ok("boom\nexit 1\n".into())), true);
    assert!(result.is_err());
    let (result, _) = call(Some(Ok("exit 0\n".into())), true);
    assert!(result.is_ok());
}

#[test]
fn detached_call_ignores_output() {
    let (result, fallbacks) = call(Some(Ok(String::new())), false);
    assert!(result.is_ok());
    assert_eq!(fallbacks, 0);
}

#[test]
fn refusal_does_not_fall_back() {
    let (result, fallbacks) = call(Some(Err(ElevateError::Refused)), false);
    assert!(matches!(result, Err(ElevateError::Refused)));
    assert_eq!(fallbacks, 0);
}

#[test]
fn missing_call_falls_back() {
    let (result, fallbacks) = call(None, true);
    assert!(result.is_ok());
    assert_eq!(fallbacks, 1);
}

#[test]
fn entry_points_pass_wait_and_prompt() {
    assert_eq!(entry(Entry::Spawn), (prompt(false), false));
    assert_eq!(entry(Entry::SpawnInstall(false)), (prompt(false), false));
    let (text, wait) = entry(Entry::SpawnInstall(true));
    assert!(text.contains("was updated"));
    assert!(!wait);
    assert_eq!(entry(Entry::Run), (prompt(false), true));
}

#[test]
fn elevated_hands_exec_the_plan_of_its_wait() {
    for wait in [false, true] {
        let called = Cell::new(false);
        let result = elevated(
            |plan, text, w| {
                called.set(true);
                assert_eq!(plan.program, std::path::Path::new("/bin/sh"));
                assert_eq!(plan.args, auth_plan(EXE, &argv(), wait).args);
                let script = match wait {
                    true => r#""$@" 2>&1; /usr/bin/printf '\nexit %s\n' "$?""#,
                    false => r#""$@" >/dev/null 2>&1 &"#,
                };
                assert_eq!(plan.args[2], script);
                assert_eq!(text, "the text");
                assert_eq!(w, wait);
                Some(Ok("exit 0\n".into()))
            },
            || Ok(()),
            EXE,
            &argv(),
            "the text",
            wait,
        );
        assert!(called.get());
        assert!(result.is_ok());
    }
}
