use std::path::{Path, PathBuf};

use clap::Parser;

use super::command::*;
use super::system::Elevate;
use super::FakeElevate;
use crate::tunnel::HelperArgs;

#[derive(Parser)]
struct Wrap {
    #[command(flatten)]
    args: HelperArgs,
}

fn args(line: &[&str]) -> HelperArgs {
    Wrap::try_parse_from(std::iter::once("helper").chain(line.iter().copied()))
        .expect("valid")
        .args
}

fn argv() -> Vec<String> {
    [
        "tunnel-helper",
        "--state",
        "/tmp/a b/it's \"x\"\\y$(touch z)",
        "--socks",
        "1080",
    ]
    .map(String::from)
    .to_vec()
}

/// Undo `shell_quote` word by word the way a POSIX shell reads a line of single-quoted words; any other
/// character outside quotes than a space between words fails the test.
fn shell_split(line: &str) -> Vec<String> {
    let (mut words, mut cur, mut in_q, mut in_word) = (Vec::new(), String::new(), false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (in_q, c) {
            (true, '\'') => in_q = false,
            (true, c) => cur.push(c),
            (false, '\'') => (in_q, in_word) = (true, true),
            (false, '\\') => {
                cur.push(chars.next().expect("escaped char"));
                in_word = true;
            }
            (false, ' ') if in_word => {
                words.push(std::mem::take(&mut cur));
                in_word = false;
            }
            (false, ' ') => {}
            (false, other) => panic!("unquoted character {other:?} in {line:?}"),
        }
    }
    assert!(!in_q, "unterminated quote");
    if in_word {
        words.push(cur);
    }
    words
}

/// Undo the AppleScript string escaping of the `do shell script "…"` literal.
fn applescript_unescape(script: &str) -> String {
    let body = script
        .strip_prefix("do shell script \"")
        .and_then(|s| s.strip_suffix("\" with administrator privileges"))
        .expect("script shape");
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next().expect("escaped char")),
            '"' => panic!("unescaped quote ends the string early"),
            c => out.push(c),
        }
    }
    out
}

#[test]
fn osascript_quotes_args() {
    let exe = Path::new("/Applications/Mesh Town's \"App\"/meshtown $(id)");
    let plan = osascript_plan(exe, &argv());
    assert_eq!(plan.program, PathBuf::from("osascript"));
    assert_eq!(plan.args[0], "-e");
    let line = applescript_unescape(&plan.args[1]);
    let line = line.strip_suffix(" >/dev/null 2>&1 &").expect("detached");
    let mut want = vec![exe.to_string_lossy().into_owned()];
    want.extend(argv());
    assert_eq!(shell_split(line), want);
}

#[test]
fn linux_root_skips_pkexec() {
    let exe = Path::new("/usr/bin/meshtown");
    let plan = linux_plan(exe, &argv(), true, || panic!("no lookup for root")).expect("plan");
    assert_eq!(
        plan,
        Plan {
            program: exe.to_path_buf(),
            args: argv()
        }
    );
}

#[test]
fn linux_user_uses_pkexec() {
    let exe = Path::new("/usr/bin/meshtown");
    let plan = linux_plan(exe, &argv(), false, || Some("/usr/bin/pkexec".into())).expect("plan");
    assert_eq!(plan.program, PathBuf::from("/usr/bin/pkexec"));
    assert_eq!(plan.args[0], "/usr/bin/meshtown");
    assert_eq!(plan.args[1..], argv()[..]);
}

#[test]
fn linux_missing_pkexec_is_no_agent() {
    let r = linux_plan(Path::new("/x"), &argv(), false, || None);
    assert!(matches!(r, Err(ElevateError::NoAgent)));
}

#[test]
fn refused_maps_to_error() {
    let cancelled = "execution error: User canceled. (-128)";
    assert!(matches!(
        osascript_failure(cancelled),
        ElevateError::Refused
    ));
    assert!(matches!(
        osascript_failure("execution error: boom (1)"),
        ElevateError::Os(_)
    ));
    assert!(matches!(windows_failure(1223), ElevateError::Refused));
    assert!(matches!(windows_failure(5), ElevateError::Os(_)));
    assert!(matches!(
        pkexec_failure(Some(126)),
        Some(ElevateError::Refused)
    ));
    assert!(matches!(
        pkexec_failure(Some(127)),
        Some(ElevateError::NoAgent)
    ));
    assert!(pkexec_failure(Some(0)).is_none());
    assert!(pkexec_failure(None).is_none());
}

#[test]
fn windows_args_quoted() {
    assert_eq!(windows_quote("plain"), "plain");
    assert_eq!(
        windows_quote("C:\\Program Files\\Mesh\\state.json"),
        "\"C:\\Program Files\\Mesh\\state.json\""
    );
    assert_eq!(windows_quote("a\"b"), "\"a\\\"b\"");
    assert_eq!(windows_quote("dir with space\\"), "\"dir with space\\\\\"");
    assert_eq!(windows_quote("a\\\"b c"), "\"a\\\\\\\"b c\"");
    assert_eq!(windows_quote(""), "\"\"");
    let v = [
        "tunnel-helper".to_string(),
        "--state".into(),
        "C:\\a b\\s\"t.json".into(),
    ];
    assert_eq!(
        windows_params(&v),
        "tunnel-helper --state \"C:\\a b\\s\\\"t.json\""
    );
}

#[test]
fn helper_args_become_argv() {
    let a = args(&[
        "--state",
        "/s",
        "--socks",
        "1080",
        "--parent",
        "7",
        "--control",
        "9",
        "--token-file",
        "/t",
    ]);
    let want = [
        "tunnel-helper",
        "--state",
        "/s",
        "--socks",
        "1080",
        "--parent",
        "7",
        "--control",
        "9",
        "--token-file",
        "/t",
    ];
    assert_eq!(a.argv(), want);
    assert_eq!(
        args(&["--restore", "--state", "/s"]).argv(),
        ["tunnel-helper", "--state", "/s", "--restore"]
    );
}

#[test]
fn fake_records_and_answers() {
    let fake = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let a = args(&["--restore", "--state", "/s"]);
    assert!(matches!(fake.spawn_helper(&a), Err(ElevateError::Refused)));
    assert!(fake.spawn_helper(&a).is_ok());
    assert_eq!(fake.calls().len(), 2);
}
