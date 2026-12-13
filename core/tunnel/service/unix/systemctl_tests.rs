use std::time::{Duration, Instant};

use super::{run_via, wait_for, ACTION_WAIT, QUERY_WAIT};

#[test]
fn a_query_is_short_and_an_action_is_long() {
    assert_eq!(wait_for(&["is-active", "--quiet", "u"]), QUERY_WAIT);
    assert_eq!(wait_for(&["restart", "u"]), ACTION_WAIT);
    assert_eq!(wait_for(&["stop", "u"]), ACTION_WAIT);
    assert!(ACTION_WAIT > Duration::from_secs(90));
}

#[test]
fn a_command_that_does_not_answer_is_an_error() {
    let start = Instant::now();
    let result = run_via("/bin/sleep", &["5"], Duration::from_millis(200));
    assert!(start.elapsed() < Duration::from_secs(3));
    assert!(result.is_err());
}

#[test]
fn the_exit_code_gives_the_answer() {
    assert!(run_via("/bin/sh", &["-c", "exit 0"], Duration::from_secs(5)).unwrap());
    assert!(!run_via("/bin/sh", &["-c", "exit 3"], Duration::from_secs(5)).unwrap());
}
