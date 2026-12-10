use super::fakes::{running, Rig};
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};
use crate::tunnel::state::{write, DnsBackup, TunnelState};

fn rig(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

/// `n` ticks in a row (a helper that does not answer is given three).
async fn ticks(rig: &Rig, n: usize) {
    for _ in 0..n {
        rig.ctl.tick().await;
    }
}

fn is_error(status: TunnelStatus, part: &str) -> bool {
    matches!(status, TunnelStatus::Error(why) if why.contains(part))
}

#[tokio::test(start_paused = true)]
async fn enable_rebinds_before_spawn() {
    let rig = rig("rebinds-first");
    rig.ctl.enable().await;
    assert_eq!(rig.events(), ["rebind:en0", "spawn", "hold::false"]);
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn enable_timeout_is_error() {
    let rig = rig("timeout");
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.enable().await;
    assert!(
        is_error(rig.ctl.status(), "in time"),
        "{:?}",
        rig.ctl.status()
    );
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
}

#[tokio::test(start_paused = true)]
async fn refused_elevation_is_error() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let rig = Rig::new("refused", elevate, Ok("en0".into()));
    rig.ctl.enable().await;
    assert!(is_error(rig.ctl.status(), "refused"));
    assert_eq!(rig.events(), ["rebind:en0", "spawn", "rebind:none"]);
}

#[tokio::test(start_paused = true)]
async fn late_refusal_is_error() {
    let elevate = FakeElevate::default().then_refusing_late(ElevateError::Refused);
    let rig = Rig::new("late", elevate, Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.enable().await;
    assert!(
        is_error(rig.ctl.status(), "refused"),
        "{:?}",
        rig.ctl.status()
    );
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
}

#[tokio::test(start_paused = true)]
async fn other_tunnel_is_error() {
    let rig = Rig::new("other", FakeElevate::default(), Err("utun3".into()));
    rig.ctl.enable().await;
    assert!(is_error(rig.ctl.status(), "utun3"));
    assert_eq!(rig.events(), ["rebind:none"], "no helper is started");
}

#[tokio::test(start_paused = true)]
async fn disable_sends_stop_then_unbinds() {
    let rig = rig("disable");
    rig.ctl.enable().await;
    rig.ctl.disable().await;
    assert_eq!(&rig.events()[3..], ["stop", "rebind:none"]);
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

fn state_file(rig: &Rig, pid: u32) {
    let state = TunnelState {
        pid,
        iface: "en0".into(),
        dns: DnsBackup::None,
        started: crate::tunnel::state::now_secs(),
    };
    write(&crate::tunnel::launch::state_path(&rig.dir), &state).unwrap();
}

#[tokio::test(start_paused = true)]
async fn stale_state_file_needs_repair() {
    let rig = rig("stale");
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
    rig.ctl.repair().await.unwrap();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert!(rig.elevate.calls()[0].contains(&"--restore".to_string()));
}

#[test]
fn live_state_file_is_off() {
    let rig = rig("live-state");
    state_file(&rig, std::process::id());
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[test]
fn no_state_file_is_off() {
    let rig = rig("no-state");
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn iface_change_reloads_and_rebinds() {
    let rig = rig("change");
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = Some(running("en1"));
    *rig.link.reloaded.lock().unwrap() = Some(running("en1"));
    rig.ctl.tick().await;
    assert_eq!(&rig.events()[3..], ["reload", "rebind:en1", "reload"]);
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en1".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn helper_gone_unbinds() {
    let rig = rig("gone");
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = None;
    ticks(&rig, 3).await;
    assert!(is_error(rig.ctl.status(), "stopped answering"));
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
}

use std::sync::atomic::Ordering;

fn remove_state_file(rig: &Rig) {
    let _ = std::fs::remove_file(crate::tunnel::launch::state_path(&rig.dir));
}

fn starting() -> crate::tunnel::client::Reply {
    crate::tunnel::client::Reply {
        state: "starting".into(),
        iface: "en0".into(),
        reason: String::new(),
        proto: 0,
    }
}

#[tokio::test(start_paused = true)]
async fn enable_waits_for_running_state() {
    let first = rig("waits-timeout");
    *first.link.current.lock().unwrap() = Some(starting());
    first.ctl.enable().await;
    assert!(
        is_error(first.ctl.status(), "in time"),
        "{:?}",
        first.ctl.status()
    );

    let second = rig("waits-then-on");
    second
        .link
        .queued
        .lock()
        .unwrap()
        .extend([starting(), starting()]);
    second.ctl.enable().await;
    assert_eq!(
        second.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn tick_same_iface_only_reloads() {
    let rig = rig("same-iface");
    rig.ctl.enable().await;
    rig.ctl.tick().await;
    assert_eq!(&rig.events()[3..], ["reload"], "no rebind");
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn tick_reload_failure_is_error_and_keeps_binding() {
    let rig = rig("reload-fails");
    rig.ctl.enable().await;
    state_file(&rig, std::process::id());
    *rig.link.current.lock().unwrap() = Some(running("en1"));
    *rig.link.reloaded.lock().unwrap() = None;
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    ticks(&rig, 3).await;
    assert!(
        is_error(rig.ctl.status(), "may still keep"),
        "{:?}",
        rig.ctl.status()
    );
    assert_eq!(&rig.events()[3..], ["reload", "reload", "reload", "stop"]);
}

#[tokio::test(start_paused = true)]
async fn held_stop_is_retried_by_tick() {
    let rig = rig("held-retry");
    rig.ctl.enable().await;
    state_file(&rig, std::process::id());
    *rig.link.current.lock().unwrap() = None;
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    ticks(&rig, 3).await;
    assert!(is_error(rig.ctl.status(), "may still keep"));
    assert!(!rig.events().contains(&"rebind:none".to_string()));
    rig.ctl.enable().await;
    assert_eq!(
        rig.elevate.calls().len(),
        1,
        "no second helper over a held one"
    );
    remove_state_file(&rig);
    rig.ctl.tick().await;
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
    match rig.ctl.status() {
        TunnelStatus::Error(why) => assert!(!why.contains("may still keep"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn stop_taken_but_state_file_stays_keeps_binding() {
    let rig = rig("file-stays");
    rig.ctl.enable().await;
    state_file(&rig, std::process::id());
    rig.ctl.disable().await;
    assert!(is_error(rig.ctl.status(), "may still keep"));
    assert_eq!(&rig.events()[3..], ["stop"]);
}

#[tokio::test(start_paused = true)]
async fn enable_twice_is_single_spawn() {
    let rig = rig("twice");
    rig.ctl.enable().await;
    rig.ctl.enable().await;
    assert_eq!(rig.elevate.calls().len(), 1);
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn enable_after_error_retries() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let rig = Rig::new("retry", elevate, Ok("en0".into()));
    rig.ctl.enable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    rig.ctl.enable().await;
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn disable_in_needs_repair_is_noop() {
    let rig = rig("repair-noop");
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    rig.ctl.disable().await;
    assert!(rig.events().is_empty());
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
}

#[tokio::test(start_paused = true)]
async fn refused_repair_keeps_needs_repair() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let rig = Rig::new("repair-refused", elevate, Ok("en0".into()));
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    assert!(rig.ctl.repair().await.is_err());
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
}

#[tokio::test(start_paused = true)]
async fn late_refused_repair_keeps_needs_repair() {
    let elevate = FakeElevate::default().then_refusing_late(ElevateError::Refused);
    let rig = Rig::new("repair-late", elevate, Ok("en0".into()));
    rig.restores.store(false, Ordering::SeqCst);
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    assert!(matches!(rig.ctl.repair().await, Err(ElevateError::Refused)));
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
}

#[tokio::test(start_paused = true)]
async fn unfinished_repair_keeps_needs_repair() {
    let rig = rig("repair-slow");
    rig.restores.store(false, Ordering::SeqCst);
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    assert!(rig.ctl.repair().await.is_err());
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
}

#[tokio::test(start_paused = true)]
async fn timeout_with_live_helper_stops_it() {
    let rig = rig("timeout-live");
    *rig.link.current.lock().unwrap() = Some(starting());
    state_file(&rig, std::process::id());
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    rig.ctl.enable().await;
    assert!(
        is_error(rig.ctl.status(), "may still keep"),
        "{:?}",
        rig.ctl.status()
    );
    assert_eq!(rig.events(), ["rebind:en0", "spawn", "stop"]);
}

#[tokio::test(start_paused = true)]
async fn disable_with_failed_stop_is_error() {
    let rig = rig("disable-fails");
    rig.ctl.enable().await;
    state_file(&rig, std::process::id());
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    rig.ctl.disable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    assert_eq!(&rig.events()[3..], ["stop"]);
}

#[tokio::test(start_paused = true)]
async fn crashed_helper_needs_repair() {
    let rig = rig("crashed");
    rig.ctl.enable().await;
    state_file(&rig, u32::MAX);
    *rig.link.current.lock().unwrap() = None;
    rig.link.stop_fails.store(true, Ordering::SeqCst);
    ticks(&rig, 3).await;
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
    rig.ctl.repair().await.unwrap();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn repair_when_on_is_refused() {
    let rig = rig("repair-on");
    rig.ctl.enable().await;
    assert!(rig.ctl.repair().await.is_err());
    assert_eq!(rig.elevate.calls().len(), 1, "no restore is started");
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn timeout_with_open_prompt_cancels_elevation() {
    let rig = rig("cancels");
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.enable().await;
    assert!(is_error(rig.ctl.status(), "in time"));
    assert_eq!(rig.elevate.cancels(), 1);
}

#[test]
fn reused_pid_state_file_needs_repair() {
    let rig = rig("reused-pid");
    let state = TunnelState {
        pid: std::process::id(),
        iface: "en0".into(),
        dns: DnsBackup::None,
        started: 1,
    };
    write(&crate::tunnel::launch::state_path(&rig.dir), &state).unwrap();
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
}

#[tokio::test(start_paused = true)]
async fn new_apps_reach_the_next_start() {
    // given: a controller started with one list, then given another
    let rig = rig("new-apps");
    rig.ctl.set_apps(vec!["old.exe".into()]);
    rig.ctl.set_apps(vec!["curl.exe".into()]);
    // when: the helper is started
    rig.ctl.enable().await;
    // then: the spawn carries `--apps`, with a file that holds the new list
    let calls = rig.elevate.calls();
    let argv = calls.last().expect("the helper was spawned");
    let at = argv.iter().position(|a| a == "--apps").expect("--apps");
    let text = std::fs::read_to_string(&argv[at + 1]).unwrap();
    assert!(
        text.contains("curl.exe") && !text.contains("old.exe"),
        "{text}"
    );
}
