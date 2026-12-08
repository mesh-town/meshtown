use std::time::{Duration, Instant};

use super::run_within;

#[test]
fn a_silent_program_is_killed_at_the_limit() {
    let start = Instant::now();
    let result = run_within("/bin/sleep", &["5"], None, Duration::from_millis(200));
    assert!(start.elapsed() < Duration::from_secs(2));
    let text = format!("{:#}", result.unwrap_err());
    assert!(text.contains("did not answer"), "{text}");
}

#[test]
fn a_quick_program_gives_its_text() {
    let text = run_within("/bin/echo", &["hello"], None, Duration::from_secs(5)).unwrap();
    assert_eq!(text.trim(), "hello");
}

#[test]
fn a_failing_program_is_an_error() {
    assert!(run_within("/usr/bin/false", &[], None, Duration::from_secs(5)).is_err());
}

#[test]
fn a_program_reads_the_given_text() {
    let text = run_within("/bin/cat", &[], Some("pass all\n"), Duration::from_secs(5));
    assert_eq!(text.unwrap(), "pass all\n");
}
