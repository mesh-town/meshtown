//! The tunnel's actor: one loop takes the wishes of the node and the periodic look, so a transition and a tick
//! never run side by side. The rest of the process talks to it through a `TunnelHandle`.

use std::sync::{Arc, OnceLock};

use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{interval, MissedTickBehavior};

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route};
use super::status::TunnelStatus;
use super::upkeep::WATCH_PERIOD;
use super::wishes::Shared;
use crate::tunnel::elevate::Elevate;

/// What the actor is asked to do.
pub(crate) enum Cmd {
    /// The setting `tunnel.enabled`: `true` turns the tunnel on, `false` turns it off.
    /// The payload is what the stub records; the actor acts on the newest wish (`Shared`), not this one.
    Wish(#[cfg_attr(not(test), allow(dead_code))] bool),
    /// Undo what a dead helper left behind; the answer is the outcome.
    /// The proxy was applied: on or off, and the port it listens on.
    Proxy {
        on: bool,
        port: u16,
    },
    Repair(oneshot::Sender<Result<(), String>>),
    /// The list or the strictness changed: while no tunnel runs, the service is told.
    Hold,
}

/// The way to the actor: commands in, status out.
#[derive(Clone)]
pub(crate) struct TunnelHandle {
    cmds: mpsc::UnboundedSender<Cmd>,
    status: watch::Receiver<TunnelStatus>,
    /// Written before a command is queued, so a waiting transition sees it at once.
    shared: Arc<Shared>,
    /// The `tunnel.apps` list at the moment of each `wish`, taken on the caller's thread before the command is sent.
    #[cfg(test)]
    wish_snapshots: Arc<std::sync::Mutex<Vec<Vec<String>>>>,
}

impl TunnelHandle {
    pub(crate) fn new(
        cmds: mpsc::UnboundedSender<Cmd>,
        status: watch::Receiver<TunnelStatus>,
    ) -> Self {
        Self {
            cmds,
            status,
            shared: Arc::default(),
            #[cfg(test)]
            wish_snapshots: Arc::default(),
        }
    }

    fn sharing(mut self, shared: Arc<Shared>) -> Self {
        self.shared = shared;
        self
    }

    pub(crate) fn wish(&self, on: bool) {
        #[cfg(test)]
        self.wish_snapshots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.shared.apps());
        self.shared.set_wish(on);
        let _ = self.cmds.send(Cmd::Wish(on));
    }

    /// The new `tunnel.apps`: a running tunnel takes the list at once.
    pub(crate) fn set_apps(&self, apps: Vec<String>) {
        self.shared.set_apps(apps);
        let _ = self.cmds.send(Cmd::Hold);
    }

    /// The new `socks.strict`: the next start of the helper takes it; a running tunnel is left be.
    pub(crate) fn set_hold(&self, hold: bool) {
        self.shared.set_hold(hold);
        let _ = self.cmds.send(Cmd::Hold);
    }

    /// The strictness the next start will ask for (tests).
    #[cfg(test)]
    pub(crate) fn hold(&self) -> bool {
        self.shared.hold()
    }

    /// The lists `wish` saw, oldest first (tests).
    #[cfg(test)]
    pub(crate) fn wish_snapshots(&self) -> Vec<Vec<String>> {
        self.wish_snapshots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Forgets the lists seen so far (tests).
    #[cfg(test)]
    pub(crate) fn clear_wish_snapshots(&self) {
        self.wish_snapshots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// The service's last refusal of the apps list or strictness, for the page; `None` when it took them.
    pub(crate) fn hold_error(&self) -> Option<String> {
        self.shared.hold_error()
    }

    /// `tunnel.enabled` as the settings say it.
    pub(crate) fn desired(&self) -> bool {
        self.shared.desired()
    }

    pub(crate) fn proxy(&self, on: bool, port: u16) {
        self.shared.tell_proxy(on, port);
        let _ = self.cmds.send(Cmd::Proxy { on, port });
    }

    pub(crate) async fn repair(&self) -> Result<(), String> {
        let (reply, answer) = oneshot::channel();
        self.cmds
            .send(Cmd::Repair(reply))
            .map_err(|_| "the tunnel control is not running".to_string())?;
        answer
            .await
            .map_err(|_| "the tunnel control stopped".to_string())?
    }

    pub(crate) fn status(&self) -> TunnelStatus {
        self.status.borrow().clone()
    }
}

static HANDLE: OnceLock<TunnelHandle> = OnceLock::new();

/// The process's one handle; `None` while no actor was started (a run without a settings file).
pub(crate) fn tunnel_handle() -> Option<&'static TunnelHandle> {
    HANDLE.get()
}

/// Whether a route is strict: `config` is `socks.strict`; a tunnel that is starting or on closes it as well.
/// `vpn` is the status of the tunnel handle, `None` when there is no handle.
pub(crate) fn strict_with(config: bool, vpn: Option<&TunnelStatus>) -> bool {
    config || vpn.is_some_and(TunnelStatus::closes_apps)
}

/// The strictness of the node's routes now: `socks.strict`, or the tunnel starting or on.
pub(crate) fn route_strict() -> bool {
    let handle = tunnel_handle();
    let status = handle.map(|h| h.status.borrow());
    strict_with(crate::proxy::pac_strict(), status.as_deref())
}

/// Makes `handle` the process's one; `false` when there already is one.
pub(crate) fn install(handle: TunnelHandle) -> bool {
    HANDLE.set(handle).is_ok()
}

/// The handle and the loop for `ctl`; the caller runs the loop. `enabled` is the setting at the start: the
/// state file of a dead helper is looked at first, then `true` turns the tunnel on.
pub(crate) fn actor<E, L, R, N>(
    ctl: std::sync::Arc<TunnelCtl<E, L, R, N>>,
    enabled: bool,
) -> (TunnelHandle, impl std::future::Future<Output = ()>)
where
    E: Elevate,
    L: HelperLink,
    R: Rebind,
    N: Route,
{
    let (tx, rx) = mpsc::unbounded_channel();
    ctl.check_start();
    let handle = TunnelHandle::new(tx, ctl.subscribe()).sharing(ctl.shared());
    ctl.shared().set_desired(enabled);
    if enabled {
        handle.wish(true);
    }
    (handle, run(ctl, rx))
}

/// The loop: a command or a tick at a time; a tick that came while a transition ran waits (`Delay`).
pub(crate) async fn run<E, L, R, N>(
    ctl: std::sync::Arc<TunnelCtl<E, L, R, N>>,
    mut cmds: mpsc::UnboundedReceiver<Cmd>,
) where
    E: Elevate,
    L: HelperLink,
    R: Rebind,
    N: Route,
{
    let mut ticks = interval(WATCH_PERIOD);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            cmd = cmds.recv() => match cmd {
                Some(cmd) => step(&ctl, cmd).await,
                None => return,
            },
            _ = ticks.tick() => ctl.tick().await,
        }
    }
}

async fn step<E, L, R, N>(ctl: &TunnelCtl<E, L, R, N>, cmd: Cmd)
where
    E: Elevate,
    L: HelperLink,
    R: Rebind,
    N: Route,
{
    match cmd {
        // The newest wish counts, not the one this command carried: a queue of on/off/on opens one window.
        Cmd::Wish(_) if !ctl.wish_is_last() => {}
        Cmd::Wish(_) if ctl.wished() => ctl.enable().await,
        Cmd::Wish(_) => ctl.disable().await,
        Cmd::Proxy { on, port } => ctl.proxy_applied(on, port).await,
        Cmd::Hold => ctl.push_hold().await,
        Cmd::Repair(reply) => {
            let _ = reply.send(ctl.repair().await.map_err(|e| e.to_string()));
        }
    }
}
