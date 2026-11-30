use std::time::Duration;

use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::client::Reply;
use crate::tunnel::elevate::FakeElevate;

/// A helper (the service on Windows) that says `failed` ends the wait at once, with its own reason, not after the
/// whole start timeout.
#[tokio::test(start_paused = true)]
async fn failed_start_is_reported_at_once() {
    let rig = Rig::new("failed-start", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = Some(Reply {
        state: "failed".into(),
        iface: String::new(),
        reason: "no adapter".into(),
        proto: 0,
    });
    let began = tokio::time::Instant::now();
    rig.ctl.enable().await;
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::Error("the system service could not start: no adapter".into())
    );
    assert!(
        began.elapsed() <= Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
}
