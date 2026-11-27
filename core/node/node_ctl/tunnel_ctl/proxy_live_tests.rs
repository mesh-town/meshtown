//! The actor told what the proxy became, as the node's restart of the proxy tells it.

use std::sync::Arc;
use std::time::Duration;

use super::actor::actor;
use super::fakes::{FakeRoute, Rig, TellingRebind};
use super::{TunnelCtl, TunnelHandle, TunnelStatus};
use crate::tunnel::elevate::FakeElevate;

type TestCtl = Arc<
    TunnelCtl<
        super::fakes::LoggedElevate,
        super::fakes::FakeLink,
        super::fakes::FakeRebind,
        super::fakes::FakeRoute,
    >,
>;

/// The fakes the tests look at, the controller and the way to its actor.
struct Live {
    elevate: Arc<FakeElevate>,
    log: super::fakes::Log,
    ctl: TestCtl,
    handle: TunnelHandle,
}

impl Live {
    fn events(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

fn started(name: &str) -> Live {
    let rig = Rig::new(name, FakeElevate::default(), Ok("en0".into()));
    let ctl: TestCtl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    Live {
        elevate: rig.elevate,
        log: rig.log,
        ctl,
        handle,
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_secs(30)).await;
}

#[tokio::test(start_paused = true)]
async fn proxy_off_after_restart_stops_tunnel() {
    let live = started("live-off");
    live.handle.wish(true);
    settle().await;
    assert!(matches!(live.ctl.status(), TunnelStatus::On { .. }));
    live.handle.proxy(false, 1080);
    tokio::time::sleep(Duration::from_millis(1)).await;
    let status = live.ctl.status();
    assert!(
        matches!(&status, TunnelStatus::Error(why) if why.contains("proxy")),
        "{status:?}"
    );
    assert!(live.events().contains(&"stop".to_string()));
}

#[tokio::test(start_paused = true)]
async fn proxy_on_after_restart_allows_enable() {
    let live = started("live-on");
    live.ctl.set_proxy(false);
    live.handle.proxy(true, 1080);
    live.handle.wish(true);
    settle().await;
    assert!(
        matches!(live.ctl.status(), TunnelStatus::On { .. }),
        "{:?}",
        live.ctl.status()
    );
    assert_eq!(live.elevate.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn proxy_port_change_reaches_helper() {
    let live = started("live-port");
    live.handle.wish(true);
    settle().await;
    live.handle.proxy(true, 4242);
    settle().await;
    assert!(
        matches!(live.ctl.status(), TunnelStatus::On { .. }),
        "{:?}",
        live.ctl.status()
    );
    let calls = live.elevate.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[0].contains(&"1080".to_string()), "{calls:?}");
    assert!(calls[1].contains(&"4242".to_string()), "{calls:?}");
    assert!(live.events().contains(&"stop".to_string()));
}

#[tokio::test(start_paused = true)]
async fn proxy_change_while_off_stays_off() {
    let live = started("live-idle");
    live.handle.proxy(true, 4242);
    settle().await;
    live.handle.proxy(false, 4242);
    settle().await;
    assert_eq!(live.ctl.status(), TunnelStatus::Off);
    assert!(live.elevate.calls().is_empty());
    assert!(!live.events().contains(&"spawn".to_string()));
}

#[tokio::test(start_paused = true)]
async fn proxy_same_port_keeps_helper() {
    let live = started("live-same");
    live.handle.wish(true);
    settle().await;
    assert!(matches!(live.ctl.status(), TunnelStatus::On { .. }));
    live.handle.proxy(true, 1080);
    settle().await;
    assert!(matches!(live.ctl.status(), TunnelStatus::On { .. }));
    assert_eq!(live.elevate.calls().len(), 1);
    assert!(!live.events().contains(&"stop".to_string()));
}

/// The slot's restart (asked for by the start itself) applies a pending port after the rebinding returned.
#[tokio::test(start_paused = true)]
async fn pending_socks_port_reaches_helper() {
    let rig = Rig::new("live-pending", FakeElevate::default(), Ok("en0".into()));
    let slot = Arc::new(std::sync::OnceLock::new());
    let rebind = TellingRebind {
        log: rig.log.clone(),
        port: 4243,
        on: true,
        handle: slot.clone(),
    };
    let ctl = TunnelCtl::new(
        rig.ctl.elevate.clone(),
        rig.link.clone(),
        rebind,
        FakeRoute::new(Ok("en0".into())),
        rig.dir.clone(),
        1080,
    );
    let (handle, run) = actor(Arc::new(ctl), false);
    crate::node::output::spawn(run);
    let _ = slot.set(handle.clone());
    handle.wish(true);
    settle().await;
    assert!(matches!(handle.status(), TunnelStatus::On { .. }));
    let calls = rig.elevate.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].contains(&"4243".to_string()), "{calls:?}");
}

/// The proxy answers the restart with "off": the helper must not start against it.
#[tokio::test(start_paused = true)]
async fn proxy_off_after_rebind_fails_the_start() {
    let rig = Rig::new("live-told-off", FakeElevate::default(), Ok("en0".into()));
    let slot = Arc::new(std::sync::OnceLock::new());
    let rebind = TellingRebind {
        log: rig.log.clone(),
        port: 1080,
        on: false,
        handle: slot.clone(),
    };
    let ctl = TunnelCtl::new(
        rig.ctl.elevate.clone(),
        rig.link.clone(),
        rebind,
        FakeRoute::new(Ok("en0".into())),
        rig.dir.clone(),
        1080,
    );
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    let _ = slot.set(handle.clone());
    handle.wish(true);
    settle().await;
    assert!(rig.elevate.calls().is_empty(), "{:?}", rig.elevate.calls());
    match handle.status() {
        TunnelStatus::Error(why) => assert!(why.contains(super::ctl::PROXY_OFF), "{why}"),
        other => panic!("{other:?}"),
    }
    let events = rig.log.lock().unwrap().clone();
    assert!(events.contains(&"rebind:none".to_string()), "{events:?}");
}
