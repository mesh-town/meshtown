//! Pure parts of the macOS Authorization Services path: the shell line that runs as root, the C strings for the
//! system call and the mapping of its results. Nothing here touches the system, so every host tests it.

// Only macOS uses this, but all hosts test it.
#![allow(dead_code)]

use std::ffi::CString;
use std::io;

use super::command::{ElevateError, Plan};

/// The status of `AuthorizationCopyRights` when the user closes the window.
const STATUS_CANCELED: i32 = -60006;
/// The status of `AuthorizationCopyRights` when the system denies the right.
const STATUS_DENIED: i32 = -60005;
/// The longest output text kept in an error.
const OUTPUT_LIMIT: usize = 500;

/// The script is a constant: the program and its words come as separate arguments, so no quoting is needed.
const SCRIPT_DETACHED: &str = r#""$@" >/dev/null 2>&1 &"#;
const SCRIPT_WAITING: &str = r#""$@" 2>&1; echo "exit $?""#;

/// `/bin/sh -c SCRIPT sh EXE ARGV…`: the shell runs the program with the words unchanged.
pub(crate) fn auth_plan(exe: &str, argv: &[String], wait: bool) -> Plan {
    let script = match wait {
        true => SCRIPT_WAITING,
        false => SCRIPT_DETACHED,
    };
    let mut args = vec![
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
        false => ElevateError::Os(io::Error::other(
            text.chars().take(OUTPUT_LIMIT).collect::<String>(),
        )),
    }
}
