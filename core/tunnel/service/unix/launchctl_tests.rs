use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::Launchctl;

/// A script that stands for `launchctl`; `body` is a `case` on the first argument.
fn script(name: &str, body: &str) -> (PathBuf, &'static str) {
    let dir = std::env::temp_dir().join(format!("lctl-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("launchctl");
    let text = format!(
        "#!/bin/sh\nDIR='{}'\ncase \"$1\" in\n{body}\nesac\n",
        dir.display()
    );
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    (
        dir,
        Box::leak(path.to_string_lossy().into_owned().into_boxed_str()),
    )
}

fn ctl(program: &'static str, query_ms: u64, change_ms: u64) -> Launchctl {
    Launchctl {
        program,
        query: Duration::from_millis(query_ms),
        change: Duration::from_millis(change_ms),
    }
}

#[test]
fn a_print_that_does_not_answer_is_an_error() {
    let (_dir, program) = script("slow-print", "print) exec sleep 5;;");
    let start = Instant::now();
    let result = ctl(program, 200, 200).loaded("x");
    assert!(start.elapsed() < Duration::from_secs(3));
    assert!(result.is_err());
}

#[test]
fn a_print_with_a_failing_code_is_not_loaded() {
    let (_dir, program) = script("no-print", "print) exit 113;;");
    assert!(!ctl(program, 2000, 2000).loaded("x").unwrap());
}

#[test]
fn a_print_with_code_zero_is_loaded() {
    let (_dir, program) = script("yes-print", "print) exit 0;;");
    assert!(ctl(program, 2000, 2000).loaded("x").unwrap());
}

#[test]
fn unload_after_a_late_bootout_waits_for_the_service_to_go() {
    // `print` says "loaded" twice, then "gone"; `bootout` does not answer in time.
    let body = "bootout) exec sleep 5;;\nprint) echo . >> \"$DIR/n\"; [ \"$(wc -l < \"$DIR/n\")\" -gt 2 ] && exit 1; exit 0;;";
    let (dir, program) = script("late-bootout", body);
    let result =
        ctl(program, 2000, 200).unload("x", Duration::from_secs(10), Duration::from_millis(20));
    assert!(result.is_ok(), "{result:?}");
    assert!(
        std::fs::read_to_string(dir.join("n"))
            .unwrap()
            .lines()
            .count()
            >= 3
    );
}

#[test]
fn unload_fails_when_the_service_stays() {
    let (_dir, program) = script("stays", "bootout) exec sleep 5;;\nprint) exit 0;;");
    let result =
        ctl(program, 2000, 200).unload("x", Duration::from_millis(300), Duration::from_millis(50));
    let text = format!("{:#}", result.unwrap_err());
    assert!(text.contains("could not unload"), "{text}");
    assert!(text.contains("did not answer"), "{text}");
}

#[test]
fn bootstrap_gives_the_text_of_a_refusal() {
    let (_dir, program) = script("refuse", "bootstrap) echo 'no way' >&2; exit 5;;");
    let text = format!("{:#}", ctl(program, 2000, 2000).bootstrap("p").unwrap_err());
    assert!(text.contains("no way"), "{text}");
}

#[test]
fn bootstrap_that_does_not_answer_is_an_error() {
    let (_dir, program) = script("slow-boot", "bootstrap) exec sleep 5;;");
    assert!(ctl(program, 2000, 200).bootstrap("p").is_err());
}
