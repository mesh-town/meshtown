//! What the rest of the process told the tunnel, readable at once: the actor works through its queue one
//! command at a time, but a transition that waits (the password window, a restarted slot) has to see the newest
//! wish and the newest proxy state without waiting for its turn in the queue.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::watch;

pub(crate) struct TunnelCtlShared {
    /// The last `tunnel.enabled` wish; `true` until someone says otherwise.
    wish: watch::Sender<bool>,
    /// The last proxy state told (on or off, and the port), and how many were told.
    proxy: Mutex<Option<(bool, u16)>>,
    tells: watch::Sender<u64>,
    /// Wishes sent, and wishes the actor has taken off its queue.
    sent: AtomicUsize,
    taken: AtomicUsize,
    /// `tunnel.enabled` as the settings say it, for the page; unlike `wish` it is `false` until told.
    desired: AtomicBool,
    /// `tunnel.apps`: the applications that go into the mesh; empty means all of them. The next start reads it.
    apps: Mutex<Vec<String>>,
    /// `socks.strict`: the next start asks the helper to keep the apps offline until the VPN is turned off.
    hold: AtomicBool,
    /// Why the service last refused the list or strictness pushed while no tunnel ran; the page shows it.
    hold_error: Mutex<Option<String>>,
}

impl Default for TunnelCtlShared {
    fn default() -> Self {
        Self {
            wish: watch::channel(true).0,
            proxy: Mutex::new(None),
            tells: watch::channel(0).0,
            sent: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
            desired: AtomicBool::new(false),
            apps: Mutex::new(Vec::new()),
            hold: AtomicBool::new(false),
            hold_error: Mutex::new(None),
        }
    }
}

impl TunnelCtlShared {
    pub(super) fn set_wish(&self, on: bool) {
        self.sent.fetch_add(1, Ordering::SeqCst);
        self.wish.send_replace(on);
        self.set_desired(on);
    }

    pub(super) fn set_desired(&self, on: bool) {
        self.desired.store(on, Ordering::SeqCst);
    }

    pub(super) fn desired(&self) -> bool {
        self.desired.load(Ordering::SeqCst)
    }

    pub(super) fn set_apps(&self, apps: Vec<String>) {
        *self.apps.lock().unwrap_or_else(|e| e.into_inner()) = apps;
    }

    pub(super) fn apps(&self) -> Vec<String> {
        self.apps.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn set_hold(&self, hold: bool) {
        self.hold.store(hold, Ordering::SeqCst);
    }

    pub(super) fn hold(&self) -> bool {
        self.hold.load(Ordering::SeqCst)
    }

    pub(super) fn set_hold_error(&self, why: Option<String>) {
        *self.hold_error.lock().unwrap_or_else(|e| e.into_inner()) = why;
    }

    pub(super) fn hold_error(&self) -> Option<String> {
        self.hold_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The actor took a wish off its queue; `true` when no newer one waits behind it (only that one is acted on).
    pub(super) fn take_is_last(&self) -> bool {
        let taken = self.taken.fetch_add(1, Ordering::SeqCst) + 1;
        taken >= self.sent.load(Ordering::SeqCst)
    }

    pub(super) fn wished(&self) -> bool {
        *self.wish.borrow()
    }

    /// The last wish is "on" and the actor has not yet taken it off its queue.
    pub(super) fn start_waits(&self) -> bool {
        self.wished() && self.sent.load(Ordering::SeqCst) > self.taken.load(Ordering::SeqCst)
    }

    /// Resolves once the last wish is "off".
    pub(super) async fn wish_off(&self) {
        let mut rx = self.wish.subscribe();
        let _ = rx.wait_for(|on| !on).await;
    }

    pub(super) fn tell_proxy(&self, on: bool, port: u16) {
        *self.proxy.lock().unwrap_or_else(|e| e.into_inner()) = Some((on, port));
        self.tells.send_modify(|n| *n += 1);
    }

    pub(super) fn tells(&self) -> u64 {
        *self.tells.borrow()
    }

    pub(super) fn proxy(&self) -> Option<(bool, u16)> {
        *self.proxy.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits up to `limit` for a proxy state told after `seen` tells; `true` when one came.
    pub(super) async fn told_after(&self, seen: u64, limit: Duration) -> bool {
        let mut rx = self.tells.subscribe();
        let came = tokio::time::timeout(limit, rx.wait_for(|n| *n > seen)).await;
        matches!(came, Ok(Ok(_)))
    }
}
