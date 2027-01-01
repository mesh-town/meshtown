use std::time::{Duration, Instant};

use super::{listed, run_command, run_timed, TimedOut};

fn sh(script: &str, wait: Duration) -> anyhow::Result<super::Ran> {
    run_timed("/bin/sh", &["-c", script], None, wait)
}

#[test]
fn a_silent_program_is_stopped_at_the_limit() {
    let start = Instant::now();
    let result = sh("exec sleep 5", Duration::from_millis(200));
    assert!(start.elapsed() < Duration::from_secs(2));
    let text = format!("{:#}", result.err().expect("an error"));
    assert!(text.contains("did not answer"), "{text}");
}

#[test]
fn a_stopped_program_leaves_no_zombie() {
    let file = std::env::temp_dir().join(format!("timed-pid-{}", std::process::id()));
    let script = format!("echo $$ > {}; exec sleep 5", file.display());
    assert!(sh(&script, Duration::from_millis(500)).is_err());
    let pid: i32 = std::fs::read_to_string(&file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _ = std::fs::remove_file(&file);
    // SAFETY: signal 0 only tests whether the process exists; a zombie still exists.
    let alive = unsafe { libc::kill(pid, 0) } == 0;
    assert!(!alive, "the child was not reaped");
}

#[test]
fn a_large_output_does_not_stop_the_program() {
    let ran = sh("head -c 3000000 /dev/zero", Duration::from_secs(20)).unwrap();
    assert!(ran.done);
    assert_eq!(ran.stdout.len(), 3_000_000);
}

#[test]
fn the_code_and_the_stderr_are_given() {
    let ran = sh("echo oops >&2; exit 3", Duration::from_secs(5)).unwrap();
    assert!(!ran.done);
    assert_eq!(ran.code, Some(3));
    assert_eq!(ran.stderr, "oops\n");
    assert_eq!(ran.text(), "oops\n");
}

#[test]
fn a_program_reads_the_given_text() {
    let ran = run_timed("/bin/cat", &[], Some("pass all\n"), Duration::from_secs(5)).unwrap();
    assert_eq!(ran.stdout, "pass all\n");
}

#[test]
fn a_missing_program_is_an_error() {
    assert!(run_timed("/nonexistent/prog", &[], None, Duration::from_secs(1)).is_err());
}

#[test]
fn a_late_answer_is_not_an_absent_service() {
    use anyhow::Context;
    let late = run_timed("/bin/sleep", &["5"], None, Duration::from_millis(200))
        .map(|ran| ran.done)
        .context("cannot run the manager");
    assert!(listed(late));
    let absent =
        run_timed("/nonexistent/prog", &[], None, Duration::from_secs(1)).map(|ran| ran.done);
    assert!(!listed(absent));
    assert!(!listed(Ok(false)));
    assert!(listed(Ok(true)));
}

#[test]
fn a_prepared_command_keeps_its_environment() {
    let sh = |script: &str, wait| {
        let mut command = std::process::Command::new("/bin/sh");
        command.env("LC_ALL", "C").args(["-c", script]);
        run_command(command, None, wait)
    };
    let ran = sh("echo $LC_ALL", Duration::from_secs(5)).unwrap();
    assert_eq!(ran.stdout, "C\n");
    let late = sh("exec sleep 5", Duration::from_millis(200));
    assert!(late.err().expect("an error").is::<TimedOut>());
}
