//! Pure parts of the elevation: command lines, quoting and the mapping of OS failures. Nothing here touches the
//! system, so every OS variant is tested on every host.

// Every system uses its own part and all of it is tested on every host, so some is unused on each build.
#![allow(dead_code)]

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// Why the helper did not start.
#[derive(Debug)]
pub(crate) enum ElevateError {
    /// The user closed the password window or refused the prompt.
    Refused,
    /// Nothing to ask with: no `pkexec`, no polkit agent, no `osascript`.
    NoAgent,
    /// `pkexec` ran, but the administrator password was wrong or not allowed.
    NotAccepted,
    /// The service was not installed; the text is the whole reason.
    NotInstalled(String),
    Os(io::Error),
}

impl fmt::Display for ElevateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused => f.write_str("the administrator prompt was refused"),
            Self::NoAgent => f.write_str(&no_agent_text(
                crate::cli::program_name::program_name(),
                cfg!(target_os = "linux"),
            )),
            Self::NotAccepted => f.write_str("the administrator password was not accepted"),
            Self::NotInstalled(why) => f.write_str(why),
            Self::Os(e) => write!(f, "cannot start the helper: {e}"),
        }
    }
}

impl std::error::Error for ElevateError {}

/// The text for `NoAgent`. On Linux it names the command that asks for the password in the terminal.
pub(crate) fn no_agent_text(program: &str, linux: bool) -> String {
    let base = "no way to ask for administrator rights";
    match linux {
        true => format!("{base}. Run \"{program} vpn on\" in a terminal"),
        false => base.to_string(),
    }
}

/// A program with its arguments.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<String>,
}

/// One shell word in single quotes; a quote inside becomes `'\''`.
pub(crate) fn shell_quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

/// A shell word: as it is when it has only plain characters, else in single quotes.
pub(crate) fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./:=-".contains(c);
    match !text.is_empty() && text.chars().all(plain) {
        true => text.to_string(),
        false => shell_quote(text),
    }
}

/// The text of an AppleScript string literal (without the surrounding quotes).
fn applescript_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The line the password window shows under the system's own text.
const PROMPT: &str = "Mesh Town wants to make changes to its VPN service.";

/// The line the password window shows when the app replaces a service of another version.
const UPDATE_PROMPT: &str = "Mesh Town was updated. Enter your password to update its VPN service.";

fn osascript_args(exe: &Path, argv: &[String], tail: &str, prompt: &str) -> Plan {
    let mut words = vec![shell_quote(&exe.to_string_lossy())];
    words.extend(argv.iter().map(|a| shell_quote(a)));
    let line = format!("{}{tail}", words.join(" "));
    let script = format!(
        "do shell script \"{}\" with administrator privileges with prompt \"{}\"",
        applescript_escape(&line),
        applescript_escape(prompt)
    );
    Plan {
        program: "osascript".into(),
        args: vec!["-e".into(), script],
    }
}

/// `osascript` arguments that run the helper detached with administrator rights: the shell line is quoted word by
/// word, then the whole line is escaped as an AppleScript string. Output goes to `/dev/null` and the helper is put
/// in the background, otherwise `osascript` would wait for it to exit.
pub(crate) fn osascript_plan(exe: &Path, argv: &[String]) -> Plan {
    osascript_args(exe, argv, " >/dev/null 2>&1 &", PROMPT)
}

/// Like `osascript_plan`; with `update` (the service is of another app version) the window says why.
pub(crate) fn osascript_install_plan(exe: &Path, argv: &[String], update: bool) -> Plan {
    osascript_args(exe, argv, " >/dev/null 2>&1 &", prompt(update))
}

/// The line of the password window; with `update` it says why the service is replaced.
pub(crate) fn prompt(update: bool) -> &'static str {
    match update {
        true => UPDATE_PROMPT,
        false => PROMPT,
    }
}

/// The same without detaching: `osascript` waits, and a non-zero exit is an error with the program's stderr.
#[cfg(target_os = "macos")]
pub(crate) fn osascript_wait_plan(exe: &Path, argv: &[String]) -> Plan {
    osascript_args(exe, argv, "", PROMPT)
}

/// `osascript` failed: error -128 is "User canceled".
pub(crate) fn osascript_failure(stderr: &str) -> ElevateError {
    match stderr.contains("(-128)") {
        true => ElevateError::Refused,
        false => ElevateError::Os(io::Error::other(stderr.trim().to_string())),
    }
}

/// How to start the helper on Linux: as is for root, else through `pkexec` (looked up by `find_pkexec`).
pub(crate) fn linux_plan(
    exe: &Path,
    argv: &[String],
    is_root: bool,
    find_pkexec: impl Fn() -> Option<PathBuf>,
) -> Result<Plan, ElevateError> {
    let exe_arg = exe.to_string_lossy().into_owned();
    if is_root {
        return Ok(Plan {
            program: exe.to_path_buf(),
            args: argv.to_vec(),
        });
    }
    let program = find_pkexec().ok_or(ElevateError::NoAgent)?;
    let args = std::iter::once(exe_arg)
        .chain(argv.iter().cloned())
        .collect();
    Ok(Plan { program, args })
}

/// Exit code of `pkexec`: 126 the dialog was dismissed or not authorized, 127 no authentication agent.
pub(crate) fn pkexec_failure(code: Option<i32>) -> Option<ElevateError> {
    match code {
        Some(126) => Some(ElevateError::Refused),
        Some(127) => Some(ElevateError::NoAgent),
        _ => None,
    }
}

/// `pkexec` ends with 127 both without an agent and after a wrong password; only its message tells them apart.
pub(crate) fn pkexec_127(stderr: &str) -> ElevateError {
    match stderr.contains("No authentication agent") {
        true => ElevateError::NoAgent,
        false => ElevateError::NotAccepted,
    }
}

/// Like `pkexec_failure`, with the text `pkexec` wrote to stderr.
pub(crate) fn pkexec_failure_stderr(code: Option<i32>, stderr: &str) -> Option<ElevateError> {
    match code {
        Some(127) => Some(pkexec_127(stderr)),
        _ => pkexec_failure(code),
    }
}

/// Like `run_outcome`, with stderr: a program that failed on its own gives its last line as the reason.
pub(crate) fn run_outcome_stderr(
    code: Option<i32>,
    stderr: &str,
    direct: bool,
) -> Result<(), ElevateError> {
    match (direct, code) {
        (false, Some(127)) => Err(pkexec_127(stderr)),
        (false, Some(126)) | (_, Some(0) | None) => run_outcome(code, direct),
        _ => match last_line(stderr) {
            Some(line) => Err(ElevateError::NotInstalled(line.to_string())),
            None => run_outcome(code, direct),
        },
    }
}

/// The last line with text, without the "Error: " of the report.
fn last_line(stderr: &str) -> Option<&str> {
    let line = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())?;
    Some(line.strip_prefix("Error: ").unwrap_or(line))
}

/// A `pkexec` that ended after the early window: a signal end is a refusal (the dialog went away with its process)
/// unless it is our own `cancel`.
pub(crate) fn late_failure(code: Option<i32>, cancelled: bool) -> Option<ElevateError> {
    match (code, cancelled) {
        (None, false) => Some(ElevateError::Refused),
        _ => pkexec_failure(code),
    }
}

/// What a `pkexec` that exited with `code` means. When the helper is started directly (`direct`, root) its own exit
/// code is not a `pkexec` answer.
pub(crate) fn pkexec_outcome(code: Option<i32>, direct: bool) -> Result<(), ElevateError> {
    match (direct, pkexec_failure(code)) {
        (false, Some(e)) => Err(e),
        _ => Ok(()),
    }
}

/// What a program that was waited for to its end (`run`) came to: 0 is success. Through `pkexec`, 126 and 127 are
/// its own answers (no, no agent) and a signal is a no; any other end is the program's own failure. A program
/// started directly (`direct`, root) has only its own failure.
pub(crate) fn run_outcome(code: Option<i32>, direct: bool) -> Result<(), ElevateError> {
    if code == Some(0) {
        return Ok(());
    }
    let own = || match code {
        Some(code) => ElevateError::Os(io::Error::other(format!(
            "the program ended with code {code}"
        ))),
        None => ElevateError::Os(io::Error::other("a signal ended the program")),
    };
    match (direct, late_failure(code, false)) {
        (false, Some(e)) => Err(e),
        _ => Err(own()),
    }
}

/// `exit` is `None` when the child did not exit within the early window: it is running, so it started.
pub(crate) fn window_outcome(exit: Option<Option<i32>>, direct: bool) -> Result<(), ElevateError> {
    match exit {
        Some(code) => pkexec_outcome(code, direct),
        None => Ok(()),
    }
}

/// The only places `pkexec` is taken from; `PATH` is not searched, as it is the user's to change.
pub(crate) const PKEXEC_PATHS: [&str; 2] = ["/usr/bin/pkexec", "/run/wrappers/bin/pkexec"];

/// The first of `paths` that `exists`.
pub(crate) fn pick_pkexec(paths: &[&str], exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    paths.iter().map(PathBuf::from).find(|p| exists(p))
}

const WINDOWS_ERROR_CANCELLED: u32 = 1223;

/// `ShellExecuteExW` failed with this `GetLastError`: the user said no in the UAC prompt.
pub(crate) fn windows_failure(code: u32) -> ElevateError {
    match code {
        WINDOWS_ERROR_CANCELLED => ElevateError::Refused,
        other => ElevateError::Os(io::Error::from_raw_os_error(other as i32)),
    }
}

/// One argument by the rules of `CommandLineToArgvW`.
pub(crate) fn windows_quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// The parameter string of `ShellExecuteExW`: the arguments, not the program.
pub(crate) fn windows_params(argv: &[String]) -> String {
    argv.iter()
        .map(|a| windows_quote(a))
        .collect::<Vec<_>>()
        .join(" ")
}
