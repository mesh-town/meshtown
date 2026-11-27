//! The tunnel following a changed interface when the node does not restart onto it.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::fakes::{running, FakeRoute, Log, Rig};
use super::links::Rebind;
use super::{TunnelCtl, TunnelStatus};
use crate::tunnel::elevate::FakeElevate;

/// A rebinding that answers the queued results in turn and writes the calls into the log like `FakeRebind`.
struct QueuedRebind(Log, Mutex<VecDeque<bool>>);

impl Rebind for QueuedRebind {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        let line = format!("rebind:{}", iface.unwrap_or("none"));
        self.0.lock().unwrap().push(line);
        self.1.lock().unwrap().pop_front().unwrap_or(true)
    }
}

#[tokio::test(start_paused = true)]
async fn follow_fails_when_rebind_refused() {
    let rig = Rig::new("follow-refused", FakeElevate::default(), Ok("en0".into()));
    let answers = Mutex::new(VecDeque::from([true, false]));
    let ctl = TunnelCtl::new(
        rig.elevate.clone(),
        rig.link.clone(),
        QueuedRebind(rig.log.clone(), answers),
        FakeRoute::new(Ok("en0".into())),
        rig.dir.clone(),
        1080,
    );
    let ctl = Arc::new(ctl);
    ctl.enable().await;
    assert_eq!(
        ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
    *rig.link.reloaded.lock().unwrap() = Some(running("en1"));
    ctl.tick().await;
    let status = ctl.status();
    assert!(
        matches!(&status, TunnelStatus::Error(why) if why.contains("did not restart")),
        "{status:?}"
    );
    assert!(rig.events().contains(&"stop".to_string()));
}
