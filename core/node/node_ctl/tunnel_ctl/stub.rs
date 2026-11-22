//! A stand-in for the process's tunnel actor: installed once per test process, it records what it is asked.

#![cfg(test)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::sync::{mpsc, watch};

use super::{install, Cmd, TunnelHandle, TunnelStatus};

/// What the stub saw, and how it answers. Tests that read or set these take `turn` first.
pub(crate) struct Stub {
    pub(crate) turn: tokio::sync::Mutex<()>,
    pub(crate) repairs: AtomicUsize,
    pub(crate) refuse_repair: AtomicBool,
    pub(crate) wishes: Mutex<Vec<bool>>,
    /// The `tunnel.apps` list the handle held when each wish was taken.
    pub(crate) apps_at_wish: Mutex<Vec<Vec<String>>>,
    /// The proxy states the node reported: on or off, and the port.
    pub(crate) proxies: Mutex<Vec<(bool, u16)>>,
}

static STUB: OnceLock<Stub> = OnceLock::new();

/// The stub; the first call installs it as the process's handle (its status is `NeedsRepair`).
pub(crate) fn stub() -> &'static Stub {
    STUB.get_or_init(|| {
        let (tx, rx) = mpsc::unbounded_channel();
        let (status, status_rx) = watch::channel(TunnelStatus::NeedsRepair);
        assert!(
            install(TunnelHandle::new(tx, status_rx)),
            "a handle was already there"
        );
        std::thread::spawn(move || serve(rx, status));
        Stub {
            turn: tokio::sync::Mutex::new(()),
            repairs: AtomicUsize::new(0),
            refuse_repair: AtomicBool::new(false),
            wishes: Mutex::new(Vec::new()),
            apps_at_wish: Mutex::new(Vec::new()),
            proxies: Mutex::new(Vec::new()),
        }
    })
}

fn serve(mut rx: mpsc::UnboundedReceiver<Cmd>, _status: watch::Sender<TunnelStatus>) {
    while let Some(cmd) = rx.blocking_recv() {
        let stub = loop {
            match STUB.get() {
                Some(stub) => break stub,
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        };
        match cmd {
            Cmd::Wish(on) => {
                let apps = super::actor::tunnel_handle()
                    .map(|h| h.apps())
                    .unwrap_or_default();
                stub.apps_at_wish.lock().unwrap().push(apps);
                stub.wishes.lock().unwrap().push(on);
            }
            Cmd::Proxy { on, port } => stub.proxies.lock().unwrap().push((on, port)),
            Cmd::Repair(reply) => {
                stub.repairs.fetch_add(1, Ordering::SeqCst);
                let refused = stub.refuse_repair.load(Ordering::SeqCst);
                let _ = reply.send(refused.then(|| "refused".to_string()).map_or(Ok(()), Err));
            }
        }
    }
}

impl Stub {
    /// Waits for the proxy reports the stub has taken to reach `n`.
    pub(crate) async fn proxies_after_wait(&self, n: usize) -> Vec<(bool, u16)> {
        for _ in 0..200 {
            if self.proxies.lock().unwrap().len() >= n {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        self.proxies.lock().unwrap().clone()
    }

    /// Waits for the wishes the stub has taken to reach `n` (the stub runs on its own thread).
    pub(crate) async fn wishes_after_wait(&self, n: usize) -> Vec<bool> {
        for _ in 0..200 {
            if self.wishes.lock().unwrap().len() >= n {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        self.wishes.lock().unwrap().clone()
    }
}
