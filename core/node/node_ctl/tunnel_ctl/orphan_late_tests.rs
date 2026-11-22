use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::actor::actor;
use super::fakes::{running, Rig};
use super::orphan_tests::{
    click_on_and_wait_for_prompt, gated, gated_cancellable, gated_failing_cancel, immediate, until,
};
use super::TunnelStatus;
use crate::tunnel::elevate::FakeElevate;
use crate::tunnel::launch;

fn stopped(log: &super::fakes::Log) -> bool {
    log.lock().unwrap().contains(&"stop".to_string())
}

/// The start returned, the wish for "off" came while the helper was silent: a taken-back start that had nothing
/// to be cancelled with (the helper may come up) is watched for.
async fn off_while_helper_starts(b: &super::orphan_tests::Blocked<super::orphan_tests::Immediate>) {
    b.handle.wish(true);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Starting);
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
    assert!(b.ctl.has_orphan());
}

#[tokio::test(start_paused = true)]
async fn off_during_linux_prompt_then_on_opens_window_at_once() {
    let rig = Rig::new("linux-prompt", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    let (elevate, ctl) = (rig.elevate.clone(), Arc::new(rig.ctl));
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(elevate.calls().len(), 2, "the second window opens at once");
    assert_eq!(elevate.cancels(), 1);
    assert!(!ctl.has_orphan());
}

#[tokio::test]
async fn late_helper_start_error_ends_orphan_at_once() {
    let b = gated("late-start-error", false);
    *b.link.current.lock().unwrap() = None;
    click_on_and_wait_for_prompt(&b).await;
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(300)).await;
    b.release.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    launch::write_start_error(&launch::state_path(&b.dir), &"cannot read the token file");
    let begun = Instant::now();
    b.handle.wish(true);
    until(|| b.calls.load(Ordering::SeqCst) == 2).await;
    assert!(begun.elapsed() < Duration::from_secs(3));
    assert!(!stopped(&b.log));
}

#[tokio::test]
async fn late_no_after_off_lets_new_on_at_once() {
    let b = gated("late-no", true);
    click_on_and_wait_for_prompt(&b).await;
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(300)).await;
    b.release.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let begun = Instant::now();
    b.handle.wish(true);
    until(|| b.calls.load(Ordering::SeqCst) == 2).await;
    assert!(begun.elapsed() < Duration::from_secs(3));
    assert!(!stopped(&b.log));
}

#[tokio::test(start_paused = true)]
async fn off_while_helper_starts_stops_it_when_it_answers() {
    let b = immediate("off-helper-starts");
    let mut seen = b.ctl.subscribe();
    off_while_helper_starts(&b).await;
    *b.link.current.lock().unwrap() = Some(running("en0"));
    b.ctl.tick().await;
    assert!(stopped(&b.log));
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
    assert!(!b.ctl.has_orphan());
    assert!(!matches!(
        *seen.borrow_and_update(),
        TunnelStatus::On { .. }
    ));
}

#[tokio::test(start_paused = true)]
async fn silent_late_helper_is_given_up_after_late_wait() {
    let b = immediate("silent-late");
    off_while_helper_starts(&b).await;
    b.handle.wish(true);
    tokio::time::sleep(Duration::from_secs(58)).await;
    assert_eq!(b.calls.load(Ordering::SeqCst), 1);
    assert_eq!(b.ctl.status(), TunnelStatus::Starting);
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(b.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn off_while_new_on_waits_for_orphan_is_off() {
    let b = immediate("off-while-waits");
    off_while_helper_starts(&b).await;
    b.handle.wish(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Starting);
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
    assert_eq!(b.calls.load(Ordering::SeqCst), 1);
}

/// A state file of a helper that is `alive` (this process) or dead (a child that has ended).
#[cfg(unix)]
fn write_state(dir: &std::path::Path, alive: bool) {
    let pid = match alive {
        true => std::process::id(),
        false => {
            let mut child = std::process::Command::new("true").spawn().unwrap();
            let pid = child.id();
            child.wait().unwrap();
            pid
        }
    };
    let state = crate::tunnel::state::TunnelState {
        pid,
        iface: "en0".into(),
        dns: crate::tunnel::state::DnsBackup::None,
        started: crate::tunnel::state::now_secs(),
    };
    crate::tunnel::state::write(&launch::state_path(dir), &state).unwrap();
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn crashed_late_helper_needs_repair_and_no_new_window() {
    let b = immediate("crashed-late");
    off_while_helper_starts(&b).await;
    *b.link.current.lock().unwrap() = Some(running("en0"));
    b.link.stop_fails.store(true, Ordering::SeqCst);
    write_state(&b.dir, false);
    b.handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::NeedsRepair);
    assert_eq!(b.calls.load(Ordering::SeqCst), 1);
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn held_late_helper_stays_watched() {
    let b = immediate("held-late");
    off_while_helper_starts(&b).await;
    *b.link.current.lock().unwrap() = Some(running("en0"));
    b.link.stop_fails.store(true, Ordering::SeqCst);
    write_state(&b.dir, true);
    b.ctl.tick().await;
    assert!(b.ctl.has_orphan());
}

/// Off came while the start blocks, then the start returns with a late refusal that can be cancelled.
async fn early_off_then_release(b: &super::orphan_tests::Blocked<super::orphan_tests::Gate>) {
    click_on_and_wait_for_prompt(b).await;
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
    b.release.send(()).unwrap();
}

#[tokio::test]
async fn off_in_early_window_cancels_when_spawn_returns() {
    let (b, cancels) = gated_cancellable("early-off-cancel");
    early_off_then_release(&b).await;
    until(|| cancels.load(Ordering::SeqCst) == 1).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(cancels.load(Ordering::SeqCst), 1);
    assert!(!b.ctl.has_orphan());
    assert!(!stopped(&b.log));
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn on_after_early_off_opens_window_at_once() {
    let (b, cancels) = gated_cancellable("early-off-on");
    early_off_then_release(&b).await;
    until(|| cancels.load(Ordering::SeqCst) == 1).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let begun = Instant::now();
    b.handle.wish(true);
    b.release.send(()).unwrap();
    until(|| b.calls.load(Ordering::SeqCst) == 2).await;
    assert!(begun.elapsed() < Duration::from_secs(3));
    assert!(!stopped(&b.log));
}

#[tokio::test]
async fn early_off_without_cancel_still_watches() {
    let b = gated("early-off-no-cancel", false);
    *b.link.current.lock().unwrap() = None;
    early_off_then_release(&b).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    b.ctl.tick().await;
    assert!(b.ctl.has_orphan());
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn failed_cancel_keeps_watching_and_stops_the_helper() {
    let (b, cancels) = gated_failing_cancel("failed-cancel");
    *b.link.current.lock().unwrap() = None;
    early_off_then_release(&b).await;
    until(|| cancels.load(Ordering::SeqCst) == 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(b.ctl.has_orphan(), "the helper may still come up");
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
    *b.link.current.lock().unwrap() = Some(running("en0"));
    b.ctl.tick().await;
    assert!(stopped(&b.log));
    assert!(!b.ctl.has_orphan());
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn off_after_password_with_failed_cancel_stops_the_helper() {
    let elevate = FakeElevate::default().failing_cancel();
    let rig = Rig::new("off-after-password", elevate, Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    let (elevate, ctl, link) = (rig.elevate.clone(), Arc::new(rig.ctl), rig.link.clone());
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(elevate.calls().len(), 1);
    handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    assert_eq!(elevate.cancels(), 1);
    assert!(ctl.has_orphan(), "not taken back: the helper may come up");
    *link.current.lock().unwrap() = Some(running("en0"));
    ctl.tick().await;
    assert!(stopped(&rig.log));
    assert!(!ctl.has_orphan());
    assert_eq!(ctl.status(), TunnelStatus::Off);
}
