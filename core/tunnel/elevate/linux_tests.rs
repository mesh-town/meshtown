use super::command::{pkexec_failure, ElevateError};

#[test]
fn pkexec_failure_codes() {
    assert!(matches!(
        pkexec_failure(Some(126)),
        Some(ElevateError::Refused)
    ));
    assert!(matches!(
        pkexec_failure(Some(127)),
        Some(ElevateError::NoAgent)
    ));
    for code in [Some(0), Some(1), None] {
        assert!(pkexec_failure(code).is_none(), "{code:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn cancel_kills_a_waiting_child() {
    use std::sync::{Arc, Mutex};
    let child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let child = Arc::new(Mutex::new(child));
    let watched = child.clone();
    let waiter = std::thread::spawn(move || super::linux::wait_child(&watched));
    std::thread::sleep(std::time::Duration::from_millis(200));
    super::linux::kill_child(&child);
    let code = waiter.join().unwrap().unwrap();
    assert_eq!(code, None, "ended by a signal");
}
