use super::*;

#[test]
fn silent_command_is_an_error_in_time() {
    let start = Instant::now();
    let found = output_within("/bin/sleep", &["5"], "", Duration::from_millis(300));
    assert!(found.is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn input_reaches_the_command_and_output_comes_back() {
    let found = output_within("/bin/cat", &[], "show key\n", Duration::from_secs(2));
    assert_eq!(found.unwrap(), "show key\n");
}

#[test]
fn failed_command_is_an_error() {
    let found = output_within("/bin/sh", &["-c", "echo out; exit 1"], "", WAIT);
    assert!(found.is_err());
}
