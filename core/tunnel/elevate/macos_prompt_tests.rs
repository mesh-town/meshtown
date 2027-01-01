use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::command::ElevateError;
use super::macos_prompt::{
    cancel_prompt, error_of, exit_code, parent_gone, prompt_args, run_child,
};

/// The slot of the window process is one per process: the tests that use it run one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn sh(script: &str) -> Result<(), ElevateError> {
    run_child(
        Path::new("/bin/sh"),
        &["-c".to_string(), script.to_string()],
    )
}

#[test]
fn exit_code_round_trips() {
    assert_eq!(exit_code(&Ok(())), 0);
    assert!(error_of(Some(exit_code(&Ok(())))).is_ok());
    for error in [
        ElevateError::Refused,
        ElevateError::NotAccepted,
        ElevateError::NoAgent,
    ] {
        let code = exit_code(&Err(error));
        let back = error_of(Some(code)).unwrap_err();
        assert_eq!(exit_code(&Err(back)), code);
    }
    assert!(matches!(error_of(Some(64)), Err(ElevateError::Refused)));
    assert!(matches!(error_of(Some(65)), Err(ElevateError::NotAccepted)));
    assert!(matches!(error_of(Some(66)), Err(ElevateError::NoAgent)));
    assert!(matches!(error_of(None), Err(ElevateError::Refused)));
    assert!(matches!(error_of(Some(99)), Err(ElevateError::Os(_))));
    let os = ElevateError::Os(std::io::Error::other("x"));
    assert!(matches!(
        error_of(Some(exit_code(&Err(os)))),
        Err(ElevateError::Os(_))
    ));
}

#[test]
fn a_refused_install_has_the_code_of_a_system_error() {
    let os = ElevateError::Os(std::io::Error::other("x"));
    let refused = ElevateError::NotInstalled("x".to_string());
    assert_eq!(exit_code(&Err(refused)), exit_code(&Err(os)));
}

#[test]
fn prompt_args_carry_no_program() {
    assert_eq!(prompt_args(false), ["tunnel-prompt"]);
    assert_eq!(prompt_args(true), ["tunnel-prompt", "--update"]);
}

#[test]
fn cancel_prompt_ends_a_waiting_child() {
    let _serial = serial();
    let runner = std::thread::spawn(|| sh("exec sleep 30"));
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    assert!(cancel_prompt());
    let result = runner.join().unwrap();
    assert!(matches!(result, Err(ElevateError::Refused)), "{result:?}");
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn service_start_cancel_ends_the_window_process() {
    use super::service::ServiceStart;
    use super::system::Elevate;

    let _serial = serial();
    let runner = std::thread::spawn(|| sh("exec sleep 30"));
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    assert!(ServiceStart.cancel_prompt());
    let result = runner.join().unwrap();
    assert!(matches!(result, Err(ElevateError::Refused)), "{result:?}");
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn cancel_prompt_without_child_is_false() {
    let _serial = serial();
    assert!(!cancel_prompt());
}

#[test]
fn child_exit_code_maps_to_error() {
    let _serial = serial();
    assert!(matches!(sh("exit 64"), Err(ElevateError::Refused)));
    assert!(sh("exit 0").is_ok());
    let text = sh("echo no window >&2; exit 3");
    assert!(matches!(&text, Err(ElevateError::Os(e)) if e.to_string() == "no window"));
}

#[test]
fn parent_change_ends_the_child() {
    assert!(!parent_gone(100, 100));
    assert!(parent_gone(100, 1));
}
