//! An elevation that cannot `--restore` (the Windows service): a state file of an earlier helper is dropped, not
//! repaired.

use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::elevate::FakeElevate;
use crate::tunnel::launch::state_path;
use crate::tunnel::state::{now_secs, write, DnsBackup, TunnelState};

fn rig(name: &str) -> Rig {
    let elevate = FakeElevate::default().without_restore();
    Rig::new(name, elevate, Ok("en0".into()))
}

fn state_file(rig: &Rig, pid: u32) {
    let state = TunnelState {
        pid,
        iface: "en0".into(),
        dns: DnsBackup::None,
        started: now_secs(),
    };
    write(&state_path(&rig.dir), &state).unwrap();
}

#[test]
fn stale_file_is_dropped_at_start() {
    let rig = rig("nr-stale");
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert!(!state_path(&rig.dir).exists());
    assert!(rig.elevate.calls().is_empty());
}

#[test]
fn live_file_stays_at_start() {
    let rig = rig("nr-live");
    state_file(&rig, std::process::id());
    rig.ctl.check_start();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert!(state_path(&rig.dir).exists());
}

#[tokio::test(start_paused = true)]
async fn repair_clears_without_helper() {
    let rig = rig("nr-repair");
    state_file(&rig, u32::MAX);
    rig.ctl.set(TunnelStatus::NeedsRepair);
    rig.ctl.repair().await.unwrap();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert!(!state_path(&rig.dir).exists());
    assert!(rig.elevate.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn enable_after_stale_file_starts() {
    let rig = rig("nr-enable");
    state_file(&rig, u32::MAX);
    rig.ctl.check_start();
    rig.ctl.enable().await;
    let calls = rig.elevate.calls();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].contains(&"--restore".to_string()));
}
