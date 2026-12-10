//! Pure parts of the macOS Authorization Services path: the shell line that runs as root, the C strings for the
//! system call and the mapping of its results. Nothing here touches the system, so every host tests it.

// Only macOS uses this, but all hosts test it.
#![allow(dead_code)]

use std::ffi::CString;
use std::io;

use super::command::{prompt, ElevateError, Plan};

/// The status of `AuthorizationCopyRights` when the user closes the window.
const STATUS_CANCELED: i32 = -60006;
/// The status of `AuthorizationCopyRights` when the system denies the right.
const STATUS_DENIED: i32 = -60005;
/// The longest output text kept in an error.
const OUTPUT_LIMIT: usize = 500;

/// The script is a constant: the program and its words come as separate arguments, so no quoting is needed.
const SCRIPT_DETACHED: &str = r#""$@" >/dev/null 2>&1 &"#;
/// The line break before `exit` keeps output without a final line break apart from the code line.
const SCRIPT_WAITING: &str = r#""$@" 2>&1; /usr/bin/printf '\nexit %s\n' "$?""#;

/// `/bin/sh -p -c SCRIPT sh EXE ARGV…`: the shell runs the program with the words unchanged. The system starts the
/// shell with the real user of the app and the effective user root; without `-p` the shell would drop the root rights.
pub(crate) fn auth_plan(exe: &str, argv: &[String], wait: bool) -> Plan {
    let script = match wait {
        true => SCRIPT_WAITING,
        false => SCRIPT_DETACHED,
    };
    let mut args = vec![
        "-p".to_string(),
        "-c".to_string(),
        script.to_string(),
        "sh".to_string(),
        exe.to_string(),
    ];
    args.extend(argv.iter().cloned());
    Plan {
        program: "/bin/sh".into(),
        args,
    }
}

/// The arguments as C strings; a NUL byte inside a word is an error.
pub(crate) fn auth_cstrings(plan: &Plan) -> Result<Vec<CString>, ElevateError> {
    plan.args
        .iter()
        .map(|a| CString::new(a.as_str()))
        .collect::<Result<_, _>>()
        .map_err(|e| ElevateError::Os(io::Error::new(io::ErrorKind::InvalidInput, e)))
}

/// The error for a status of the Authorization Services.
pub(crate) fn auth_status(status: i32) -> ElevateError {
    match status {
        STATUS_CANCELED => ElevateError::Refused,
        STATUS_DENIED => ElevateError::NotAccepted,
        other => ElevateError::Os(io::Error::other(format!(
            "authorization failed with status {other}"
        ))),
    }
}

/// The result of a program that ran with `wait`: its last line is `exit N`.
pub(crate) fn auth_wait_result(output: &str) -> Result<(), ElevateError> {
    let lines: Vec<&str> = output.lines().filter(|l| !l.trim().is_empty()).collect();
    let code = lines.last().and_then(|l| l.trim().strip_prefix("exit "));
    match code.map(|c| c.trim().parse::<i32>()) {
        Some(Ok(0)) => Ok(()),
        Some(Ok(n)) => Err(failure_text(&lines[..lines.len() - 1], n)),
        _ => Err(ElevateError::Os(io::Error::other(
            "the program did not report its exit code",
        ))),
    }
}

fn failure_text(lines: &[&str], code: i32) -> ElevateError {
    let text = lines.join("\n");
    let text = text.trim();
    match text.is_empty() {
        true => ElevateError::Os(io::Error::other(format!(
            "the program ended with code {code}"
        ))),
        false => ElevateError::Os(io::Error::other(last_chars(text, OUTPUT_LIMIT))),
    }
}

/// The last `limit` characters of the text: the cause of a failure is usually at the end.
fn last_chars(text: &str, limit: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(limit)).collect()
}

/// The entry points of the macOS module.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry {
    Spawn,
    SpawnInstall(bool),
    Run,
}

/// The window text and the wait flag of an entry point.
pub(crate) fn entry(kind: Entry) -> (&'static str, bool) {
    match kind {
        Entry::Spawn => (prompt(false), false),
        Entry::SpawnInstall(update) => (prompt(update), false),
        Entry::Run => (prompt(false), true),
    }
}

/// Runs the program as root. `exec` shows the window; `None` from it means the system has no such call, and then
/// only `fallback` runs. A refusal or a failure after the window never reaches `fallback`.
pub(crate) fn elevated(
    exec: impl FnOnce(&Plan, &str, bool) -> Option<Result<String, ElevateError>>,
    fallback: impl FnOnce() -> Result<(), ElevateError>,
    exe: &str,
    argv: &[String],
    prompt: &str,
    wait: bool,
) -> Result<(), ElevateError> {
    let plan = auth_plan(exe, argv, wait);
    match exec(&plan, prompt, wait) {
        Some(result) => finish(result, wait),
        None => fallback(),
    }
}

fn finish(result: Result<String, ElevateError>, wait: bool) -> Result<(), ElevateError> {
    match wait {
        true => result.and_then(|out| auth_wait_result(&out)),
        false => result.map(drop),
    }
}
