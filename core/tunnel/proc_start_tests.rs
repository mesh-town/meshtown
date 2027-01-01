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

/// A `stat` line of a process whose name holds parentheses and a state letter.
fn stat(state: &str) -> String {
    let fields: Vec<String> = (4..=21).map(|n| n.to_string()).collect();
    format!("7 (a) Z (b) {state} {} 4242 23", fields.join(" "))
}

#[test]
fn a_zombie_state_is_read_after_the_name() {
    assert!(!super::stat_is_dead(&stat("S")));
    assert!(super::stat_is_dead(&stat("Z")));
    assert!(super::stat_is_dead(&stat("X")));
    assert!(!super::stat_is_dead("7 (a"));
    assert!(!super::stat_is_dead("7 (a)"));
}

#[test]
fn the_start_ticks_are_field_22() {
    assert_eq!(super::linux_start_ticks(&stat("S")), Some(4242));
    assert_eq!(super::linux_start_ticks("7 (a) S 4"), None);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn two_starts_in_one_second_differ() {
    let sleep = || {
        std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("spawn sleep")
    };
    let mut first = sleep();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let mut second = sleep();
    let marks = (
        super::start_mark(first.id()),
        super::start_mark(second.id()),
    );
    for child in [&mut first, &mut second] {
        child.kill().expect("kill the child");
        child.wait().expect("collect the child");
    }
    assert!(marks.0.is_some() && marks.1.is_some(), "{marks:?}");
    assert_ne!(marks.0, marks.1);
}
