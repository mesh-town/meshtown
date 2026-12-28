use super::*;
use std::thread::sleep;

#[test]
fn clock_goes_forward() {
    let first = now();
    sleep(Duration::from_millis(20));
    let passed = now().saturating_sub(first);
    assert!(passed >= Duration::from_millis(20), "{passed:?}");
    assert!(passed < Duration::from_secs(5), "{passed:?}");
}

// Zero is the answer of a failed system call.
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "linux",
    target_os = "android"
))]
#[test]
fn clock_is_not_zero() {
    assert_ne!(now(), Duration::ZERO);
}
