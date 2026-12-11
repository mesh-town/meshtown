//! Keeping the apps offline: the strictness goes to the service with the start, and the release is sent only
//! when the VPN was turned off and the helper is confirmed gone.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::actor::actor;
use super::fakes::{stuck_ctl, Rig};
use super::links::Session;
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};
use crate::tunnel::state::{write, DnsBackup, TunnelState};

fn fresh(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

/// A state file of a helper that is alive (this very process).
fn live_state_file(rig: &Rig) {
    let state = TunnelState {
        pid: std::process::id(),
        iface: "en0".into(),
        dns: DnsBackup::None,
        started: crate::tunnel::state::now_secs(),
    };
    write(&crate::tunnel::launch::state_path(&rig.dir), &state).unwrap();
}

fn remove_state_file(rig: &Rig) {
    let _ = std::fs::remove_file(crate::tunnel::launch::state_path(&rig.dir));
}

fn off(rig: &Rig) {
    rig.ctl.shared.set_wish(false);
}

fn has(rig: &Rig, word: &str) -> bool {
    rig.events().iter().any(|e| e == word)
}

fn session() -> Session {
    Session {
        port: 1,
        token: "t".into(),
    }
}

#[tokio::test(start_paused = true)]
async fn strict_reaches_start() {
    let rig = fresh("hold-reaches");
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    assert!(rig.elevate.holds()[0]);
    let rig = fresh("hold-absent");
    rig.ctl.enable().await;
    assert!(!rig.elevate.holds()[0]);
}

#[tokio::test(start_paused = true)]
async fn live_strict_applies_next_start() {
    let rig = fresh("hold-live");
    rig.ctl.enable().await;
    let before = rig.events();
    rig.ctl.set_hold(true);
    assert_eq!(rig.events(), before, "a running tunnel is left be");
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
    rig.ctl.disable().await;
    rig.ctl.enable().await;
    let holds = rig.elevate.holds();
    assert!(!holds[0]);
    assert!(holds[1]);
}

#[tokio::test(start_paused = true)]
async fn off_releases_after_confirmed_stop() {
    let rig = fresh("off-releases");
    rig.ctl.enable().await;
    off(&rig);
    rig.ctl.disable().await;
    assert_eq!(&rig.events()[3..], ["stop", "release", "rebind:none"]);
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn off_releases_before_sockets_are_plain() {
    let (ctl, log) = stuck_ctl("off-before-plain");
    ctl.set_hold(true);
    ctl.enable().await;
    ctl.shared.set_wish(false);
    let done = tokio::time::timeout(std::time::Duration::from_secs(5), ctl.disable()).await;
    assert!(done.is_err(), "the restart to plain sockets never ends");
    assert!(log.lock().unwrap().contains(&"release".to_string()));
    assert_eq!(ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn off_ends_wait_after_tunnel_fell_while_on() {
    use std::time::Duration;
    let (ctl, log) = stuck_ctl("fell-then-off");
    let ctl = Arc::new(ctl);
    ctl.set_hold(true);
    ctl.shared.set_wish(true);
    ctl.enable().await;
    let task = crate::node::output::spawn({
        let ctl = ctl.clone();
        async move { ctl.fail("x".into()).await }
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!task.is_finished(), "the restart to plain sockets runs");
    assert!(!log.lock().unwrap().contains(&"release".to_string()));
    ctl.shared.set_wish(false);
    let done = tokio::time::timeout(Duration::from_secs(1), task).await;
    assert!(done.is_ok(), "the wish for off ends the wait");
}

#[tokio::test(start_paused = true)]
async fn off_without_session_sends_release() {
    let rig = fresh("off-no-session");
    rig.ctl
        .set(TunnelStatus::Error("the helper stopped".into()));
    off(&rig);
    rig.ctl.disable().await;
    assert!(
        has(&rig, "release") && !has(&rig, "stop"),
        "{:?}",
        rig.events()
    );
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn held_stop_does_not_release() {
    let rig = fresh("held-no-release");
    rig.ctl.enable().await;
    live_state_file(&rig);
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    off(&rig);
    rig.ctl.disable().await;
    assert!(
        has(&rig, "stop") && !has(&rig, "release"),
        "{:?}",
        rig.events()
    );
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
}

#[tokio::test(start_paused = true)]
async fn needs_repair_off_does_not_release() {
    let rig = fresh("repair-no-release");
    rig.ctl.set(TunnelStatus::NeedsRepair);
    off(&rig);
    rig.ctl.disable().await;
    assert!(
        !has(&rig, "release") && !has(&rig, "stop"),
        "{:?}",
        rig.events()
    );
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
}

#[tokio::test(start_paused = true)]
async fn fail_does_not_release() {
    let rig = fresh("fail-no-release");
    rig.ctl.enable().await;
    rig.ctl
        .fail("the system service stopped answering".into())
        .await;
    assert!(
        has(&rig, "stop") && !has(&rig, "release"),
        "{:?}",
        rig.events()
    );
}

#[tokio::test(start_paused = true)]
async fn proxy_off_does_not_release() {
    let rig = fresh("proxy-off-no-release");
    rig.ctl.enable().await;
    rig.ctl.set_proxy(false);
    rig.ctl.tick().await;
    assert!(
        has(&rig, "stop") && !has(&rig, "release"),
        "{:?}",
        rig.events()
    );
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
}

#[tokio::test(start_paused = true)]
async fn tick_retry_does_not_release() {
    let rig = fresh("retry-no-release");
    rig.ctl.enable().await;
    live_state_file(&rig);
    *rig.link.current.lock().unwrap() = None;
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    for _ in 0..3 {
        rig.ctl.tick().await;
    }
    rig.link.stop_fails.store(false, Ordering::SeqCst);
    remove_state_file(&rig);
    rig.ctl.tick().await;
    assert!(
        has(&rig, "stop") && !has(&rig, "release"),
        "{:?}",
        rig.events()
    );
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
}

#[tokio::test(start_paused = true)]
async fn tick_retry_after_off_releases() {
    let rig = fresh("retry-off-release");
    rig.ctl.enable().await;
    live_state_file(&rig);
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    off(&rig);
    rig.ctl.disable().await;
    assert!(!has(&rig, "release"));
    rig.link.stop_fails.store(false, Ordering::SeqCst);
    remove_state_file(&rig);
    rig.ctl.tick().await;
    let events = rig.events();
    assert_eq!(events[events.len() - 2], "release", "{events:?}");
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn release_error_sets_error() {
    let rig = fresh("release-error");
    rig.ctl.enable().await;
    rig.link.release_fails.store(true, Ordering::SeqCst);
    off(&rig);
    rig.ctl.disable().await;
    let want = "Apps in the virtual network stay offline: no way. To fix this, turn on the virtual network. Then turn it off. Or run \"meshtown tunnel-service release\".";
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want.into()));
}

#[tokio::test(start_paused = true)]
async fn node_stop_sends_no_stop_or_release() {
    let rig = fresh("node-stop");
    let (log, ctl) = (rig.log.clone(), Arc::new(rig.ctl));
    let (handle, run) = actor(ctl.clone(), true);
    let task = crate::node::output::spawn(run);
    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
    assert!(matches!(ctl.status(), TunnelStatus::On { .. }));
    // The node ends: the handle goes, the loop ends, nothing is sent.
    drop(handle);
    task.await.unwrap();
    let events = log.lock().unwrap().clone();
    assert!(!events.contains(&"stop".to_string()), "{events:?}");
    assert!(!events.contains(&"release".to_string()), "{events:?}");
}

#[tokio::test(start_paused = true)]
async fn orphan_late_off_releases() {
    let rig = fresh("orphan-off");
    off(&rig);
    assert!(rig.ctl.stop_late(&session()).await);
    assert_eq!(rig.events(), ["stop", "release"]);
}

#[tokio::test(start_paused = true)]
async fn orphan_late_on_does_not_release() {
    let rig = fresh("orphan-on");
    assert!(rig.ctl.stop_late(&session()).await);
    assert_eq!(rig.events(), ["stop"]);
}

#[tokio::test(start_paused = true)]
async fn strict_failure_suffix_only_with_hold() {
    let note = " Apps in the virtual network stay offline until you turn the virtual network off.";
    let rig = fresh("suffix-strict");
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    rig.ctl
        .fail("the system service stopped answering".into())
        .await;
    let want = format!("the system service stopped answering.{note}");
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want));

    let rig = fresh("suffix-plain");
    rig.ctl.enable().await;
    rig.ctl
        .fail("the system service stopped answering".into())
        .await;
    let plain = TunnelStatus::Error("the system service stopped answering".into());
    assert_eq!(rig.ctl.status(), plain);

    // The service refused the start itself: no protection was set, so nothing to say about it.
    let refused = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let rig = Rig::new("suffix-refused", refused, Ok("en0".into()));
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    match rig.ctl.status() {
        TunnelStatus::Error(why) => assert!(!why.contains("stay offline"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn offline_note_once_and_not_when_off() {
    let note = " Apps in the virtual network stay offline until you turn the virtual network off.";
    let rig = fresh("note-once");
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    live_state_file(&rig);
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    rig.ctl.fail("x".into()).await;
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    match rig.ctl.status() {
        TunnelStatus::Error(why) => assert_eq!(why.matches(note).count(), 1, "{why}"),
        other => panic!("{other:?}"),
    }

    let rig = fresh("note-off");
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    off(&rig);
    rig.ctl.fail("x".into()).await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Error("x".into()));
    let events = rig.events();
    assert_eq!(events[events.len() - 2], "release", "{:?}", rig.events());
}

#[tokio::test(start_paused = true)]
async fn release_error_then_off_clears() {
    let rig = fresh("release-error-clears");
    rig.ctl.enable().await;
    rig.link.release_fails.store(true, Ordering::SeqCst);
    off(&rig);
    rig.ctl.disable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    rig.link.release_fails.store(false, Ordering::SeqCst);
    rig.ctl.disable().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    let events = rig.events();
    assert_eq!(events[events.len() - 2], "release", "{:?}", rig.events());

    // The same error, then the wish is "on": the start goes through.
    let rig = fresh("release-error-on");
    rig.ctl.enable().await;
    rig.link.release_fails.store(true, Ordering::SeqCst);
    off(&rig);
    rig.ctl.disable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    rig.ctl.shared.set_wish(true);
    rig.ctl.enable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
}

/// A rig whose release failed after the VPN was turned off: the status is the release error.
async fn failed_release(name: &str) -> Rig {
    let rig = fresh(name);
    rig.ctl.enable().await;
    rig.link.release_fails.store(true, Ordering::SeqCst);
    off(&rig);
    rig.ctl.disable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    rig
}

fn releases(rig: &Rig) -> usize {
    rig.events().iter().filter(|e| *e == "release").count()
}

#[tokio::test(start_paused = true)]
async fn tick_retries_failed_release_and_clears_error() {
    let rig = failed_release("tick-retries-release").await;
    rig.link.release_fails.store(false, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    let events = rig.events();
    assert_eq!(events.last().unwrap(), "release", "{:?}", rig.events());
}

#[tokio::test(start_paused = true)]
async fn tick_keeps_error_while_release_fails() {
    let rig = failed_release("tick-keeps-error").await;
    let (status, before) = (rig.ctl.status(), releases(&rig));
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), status);
    assert_eq!(releases(&rig), before + 2, "{:?}", rig.events());
}

#[tokio::test(start_paused = true)]
async fn tick_does_not_retry_release_when_wished_on() {
    let rig = failed_release("tick-no-retry-on").await;
    let (status, before) = (rig.ctl.status(), releases(&rig));
    rig.ctl.shared.set_wish(true);
    rig.ctl.tick().await;
    assert_eq!(releases(&rig), before, "{:?}", rig.events());
    assert_eq!(rig.ctl.status(), status);
}

#[tokio::test(start_paused = true)]
async fn new_start_forgets_the_failed_release() {
    let rig = failed_release("new-start-forgets").await;
    rig.ctl.shared.set_wish(true);
    rig.ctl.set_proxy(false);
    rig.ctl.enable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    let before = releases(&rig);
    off(&rig);
    rig.ctl.tick().await;
    assert_eq!(releases(&rig), before, "{:?}", rig.events());
}
