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

const PROMPT_TAIL: &str = "\" with administrator privileges with prompt \"Mesh Town wants to make changes to its VPN service.\"";

/// Undo the AppleScript string escaping of the `do shell script "…"` literal.
fn applescript_unescape(script: &str) -> String {
    let body = script
        .strip_prefix("do shell script \"")
        .and_then(|s| s.strip_suffix(PROMPT_TAIL))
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
fn osascript_prompt_names_the_app() {
    let plan = osascript_plan(Path::new("/usr/bin/meshtown"), &argv());
    assert!(plan.args[1]
        .ends_with(" with prompt \"Mesh Town wants to make changes to its VPN service.\""));
}

#[test]
fn update_prompt_says_why() {
    let exe = Path::new("/usr/bin/meshtown");
    let update = osascript_install_plan(exe, &argv(), true);
    assert!(update.args[1].contains("was updated"), "{:?}", update.args);
    let first = osascript_plan(exe, &argv());
    assert!(osascript_install_plan(exe, &argv(), true).args[1].contains("was updated"));
    assert_eq!(
        osascript_install_plan(exe, &argv(), false).args[1],
        first.args[1]
    );
    assert!(!first.args[1].contains("was updated"));
    assert!(first.args[1].contains("Mesh Town wants to make changes to its VPN service."));
}

#[cfg(target_os = "macos")]
#[test]
fn osascript_wait_plan_does_not_detach() {
    let exe = Path::new("/Applications/Mesh Town's \"App\"/meshtown $(id)");
    let plan = osascript_wait_plan(exe, &argv());
    let line = applescript_unescape(&plan.args[1]);
    assert!(!line.contains(" &"));
    assert!(!line.contains("/dev/null"));
    let line = line.strip_prefix("do shell script \"").unwrap_or(&line);
    let mut want = vec![exe.to_string_lossy().into_owned()];
    want.extend(argv());
    let word = shell_split(line.strip_suffix(PROMPT_TAIL).unwrap_or(line));
    assert_eq!(word, want);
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
    assert_eq!(windows_quote("a\tb"), "\"a\tb\"");
    assert_eq!(windows_quote("a\nb"), "\"a\nb\"");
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

#[test]
fn pkexec_outcome_by_path() {
    assert!(matches!(
        pkexec_outcome(Some(126), false),
        Err(ElevateError::Refused)
    ));
    assert!(matches!(
        pkexec_outcome(Some(127), false),
        Err(ElevateError::NoAgent)
    ));
    assert!(pkexec_outcome(Some(0), false).is_ok());
    assert!(pkexec_outcome(Some(1), false).is_ok());
    assert!(pkexec_outcome(None, false).is_ok());
    // root: the helper's own exit code is not a pkexec answer
    assert!(pkexec_outcome(Some(126), true).is_ok());
    assert!(pkexec_outcome(Some(127), true).is_ok());
    // exit within the window is judged, no exit within it means started
    assert!(matches!(
        window_outcome(Some(Some(126)), false),
        Err(ElevateError::Refused)
    ));
    assert!(matches!(
        window_outcome(Some(Some(127)), false),
        Err(ElevateError::NoAgent)
    ));
    assert!(window_outcome(None, false).is_ok());
}

#[test]
fn pkexec_is_taken_from_fixed_paths_only() {
    assert_eq!(
        PKEXEC_PATHS,
        ["/usr/bin/pkexec", "/run/wrappers/bin/pkexec"]
    );
    let only_nix = |p: &Path| p == Path::new("/run/wrappers/bin/pkexec");
    assert_eq!(
        pick_pkexec(&PKEXEC_PATHS, only_nix),
        Some(PathBuf::from("/run/wrappers/bin/pkexec"))
    );
    assert_eq!(
        pick_pkexec(&PKEXEC_PATHS, |_| true),
        Some(PathBuf::from("/usr/bin/pkexec"))
    );
    assert_eq!(pick_pkexec(&PKEXEC_PATHS, |_| false), None);
}

#[test]
fn pkexec_127_without_agent_is_no_agent() {
    let text = "Error executing command as another user: No authentication agent found.";
    assert!(matches!(
        pkexec_failure_stderr(Some(127), text),
        Some(ElevateError::NoAgent)
    ));
}

#[test]
fn pkexec_127_otherwise_is_not_accepted() {
    let text = "Error executing command as another user: Not authorized";
    assert!(matches!(
        pkexec_failure_stderr(Some(127), text),
        Some(ElevateError::NotAccepted)
    ));
    assert_eq!(
        ElevateError::NotAccepted.to_string(),
        "the administrator password was not accepted"
    );
}

#[test]
fn pkexec_126_is_refused() {
    assert!(matches!(
        pkexec_failure_stderr(Some(126), "Not authorized"),
        Some(ElevateError::Refused)
    ));
    assert!(matches!(
        run_outcome_stderr(Some(127), "Not authorized", true),
        Err(ElevateError::NotInstalled(_))
    ));
}

#[test]
fn no_agent_names_vpn_on_on_linux() {
    let text = no_agent_text("meshtown", true);
    assert!(
        text.contains("Run \"meshtown vpn on\" in a terminal"),
        "{text}"
    );
    let other = no_agent_text("meshtown", false);
    assert_eq!(other, "no way to ask for administrator rights");
}

// The web page (`home/vpn-refused.ts`) compares the start of this text to tell a refused prompt from other errors.
#[test]
fn refused_text_is_what_the_page_matches() {
    assert_eq!(
        ElevateError::Refused.to_string(),
        "the administrator prompt was refused"
    );
}

fn reason(code: i32, stderr: &str, direct: bool) -> String {
    match run_outcome_stderr(Some(code), stderr, direct) {
        Err(ElevateError::NotInstalled(why)) => why,
        Err(ElevateError::Os(e)) => e.to_string(),
        other => panic!("{other:?}"),
    }
}

/// The reason of the program is the whole text; only a text without it says the helper did not start.
#[test]
fn a_reason_is_shown_without_added_words() {
    let shown = |stderr| {
        let failed = run_outcome_stderr(Some(1), stderr, false);
        failed.unwrap_err().to_string()
    };
    assert_eq!(shown("Error: the folder is open"), "the folder is open");
    assert_eq!(
        shown(""),
        "cannot start the helper: the program ended with code 1"
    );
}

#[test]
fn a_failed_install_tells_its_reason() {
    let text = "a note from the program\nError: the folder is open\n\n";
    assert_eq!(reason(1, text, false), "the folder is open");
    assert!(matches!(
        run_outcome_stderr(Some(126), text, false),
        Err(ElevateError::Refused)
    ));
    assert!(matches!(
        run_outcome_stderr(Some(127), text, false),
        Err(ElevateError::NotAccepted)
    ));
    assert!(run_outcome_stderr(Some(0), text, false).is_ok());
    assert!(matches!(
        run_outcome_stderr(None, text, false),
        Err(ElevateError::Refused)
    ));
    assert_eq!(
        match run_outcome_stderr(None, text, true) {
            Err(ElevateError::Os(e)) => e.to_string(),
            other => panic!("{other:?}"),
        },
        "a signal ended the program"
    );
}

#[test]
fn a_program_without_a_reason_gives_its_code() {
    for stderr in ["", " \n\n"] {
        assert_eq!(reason(1, stderr, false), "the program ended with code 1");
    }
}

#[test]
fn the_codes_of_a_direct_program_are_its_own() {
    for code in [126, 127] {
        assert_eq!(reason(code, "Error: no room", true), "no room");
    }
}

#[test]
fn the_error_word_is_cut_once() {
    assert_eq!(reason(1, "Error: Error: no", true), "Error: no");
    assert_eq!(reason(1, "plain text", false), "plain text");
}
