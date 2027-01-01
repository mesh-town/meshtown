use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::parent::{pid_alive, watch};

const FAST: Duration = Duration::from_millis(10);

#[tokio::test]
async fn parent_gone_triggers_stop() {
    let stop = CancellationToken::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        watch(7, stop.clone(), FAST, |_| false),
    )
    .await
    .expect("the watch ends when the parent is gone");
    assert!(stop.is_cancelled());
}

#[tokio::test]
async fn parent_alive_keeps_running() {
    let stop = CancellationToken::new();
    let ended = tokio::time::timeout(
        Duration::from_millis(200),
        watch(7, stop.clone(), FAST, |_| true),
    )
    .await;
    assert!(
        ended.is_err(),
        "the watch keeps going while the parent lives"
    );
    assert!(!stop.is_cancelled());
}

#[test]
fn own_pid_is_alive() {
    assert!(pid_alive(std::process::id()));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn wait_until_not_alive(pid: u32) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if !pid_alive(pid) {
            return true;
        }
        std::thread::sleep(FAST);
    }
    false
}

#[cfg(target_os = "macos")]
#[test]
fn zombie_child_is_not_alive() {
    let mut child = std::process::Command::new("/usr/bin/true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    // The child is never waited for until the end, so it ends up a zombie.
    assert!(
        wait_until_not_alive(pid),
        "an exited, uncollected child counts as gone"
    );
    child.wait().expect("collect the child");
    assert!(!pid_alive(pid));
}

#[cfg(target_os = "macos")]
#[test]
fn running_child_is_alive_until_killed() {
    let mut child = std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .expect("spawn sleep");
    let pid = child.id();
    assert!(pid_alive(pid), "a running process is alive");
    child.kill().expect("kill the child");
    child.wait().expect("collect the child");
    assert!(!pid_alive(pid));
}

#[cfg(target_os = "linux")]
#[test]
fn linux_zombie_child_is_not_alive() {
    let mut child = std::process::Command::new("/usr/bin/true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    assert!(
        wait_until_not_alive(pid),
        "an exited, uncollected child counts as gone"
    );
    child.wait().expect("collect the child");
}
