use super::{is_ours, start_time};
use crate::tunnel::state::now_secs;

#[test]
fn own_pid_has_start_time() {
    let began = start_time(std::process::id()).expect("the start of this process is readable");
    let now = now_secs();
    assert!(began <= now + 1, "started {began}, now {now}");
    assert!(
        began + 86_400 > now,
        "this test process is younger than a day"
    );
}

#[test]
fn reused_pid_is_not_ours() {
    let pid = std::process::id();
    assert!(
        !is_ours(pid, 1),
        "a file written long before this process began"
    );
    assert!(
        is_ours(pid, now_secs()),
        "a file written after the process began"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn is_zombie_false_when_unreadable() {
    assert!(!super::is_zombie(u32::MAX));
    assert!(!super::is_zombie(std::process::id()));
}
