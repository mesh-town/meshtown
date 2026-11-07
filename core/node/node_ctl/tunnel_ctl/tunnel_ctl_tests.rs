use super::fakes::{running, Rig};
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};
use crate::tunnel::state::{write, DnsBackup, TunnelState};

fn rig(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

fn is_error(status: TunnelStatus, part: &str) -> bool {
    matches!(status, TunnelStatus::Error(why) if why.contains(part))
}

#[tokio::test(start_paused = true)]
async fn enable_rebinds_before_spawn() {
    let rig = rig("rebinds-first");
    rig.ctl.enable().await;
    assert_eq!(rig.events(), ["rebind:en0", "spawn"]);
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
    assert_eq!(&rig.events()[2..], ["stop", "rebind:none"]);
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

fn state_file(rig: &Rig, pid: u32) {
    let state = TunnelState {
        pid,
        iface: "en0".into(),
        dns: DnsBackup::None,
        started: 1,
    };
    write(&crate::tunnel::launch::state_path(&rig.dir), &state).unwrap();
}

#[test]
fn stale_state_file_needs_repair() {
    let rig = rig("stale");
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
    rig.ctl.repair().unwrap();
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
    assert_eq!(&rig.events()[2..], ["reload", "rebind:en1"]);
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
    rig.ctl.tick().await;
    assert!(is_error(rig.ctl.status(), "stopped answering"));
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
}
