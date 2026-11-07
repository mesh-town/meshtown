//! The tunnel interface handle: socket binding, the exit's choice and the manual network change event.

use super::*;
use crate::transport::net::stream::BoxFuture;
use crate::transport::net_hyper::netchange::{react_loop, NetEvent, NetReact, WithManual};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

const LOOPBACK: &str = if cfg!(target_os = "linux") {
    "lo"
} else {
    "lo0"
};

fn local() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, 0))
}

#[test]
fn no_iface_binds_plain() {
    let tunnel = Tunnel::default();
    let sock = tunnel.bind(local()).expect("plain bind");
    assert!(sock.local_addr().unwrap().port() != 0);
}

#[test]
fn set_iface_binds_to_it() {
    let tunnel = Tunnel::default();
    tunnel.set(Some("no-such-iface0"));
    // A named interface goes through the binding facade: a missing one refuses (a plain bind would succeed).
    assert!(tunnel.bind(local()).is_err());
    tunnel.set(Some(LOOPBACK));
    if cfg!(any(target_os = "macos", target_os = "linux")) {
        assert!(tunnel.bind(local()).is_ok());
    }
}

#[derive(Default)]
struct Counter {
    suspends: AtomicUsize,
    resumes: AtomicUsize,
}

impl NetReact for Counter {
    fn close_sessions(&self, _code: u32, _reason: &[u8]) -> usize {
        0
    }
    fn suspend(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async {
            self.suspends.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
    fn resume(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async {
            self.resumes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

#[tokio::test(start_paused = true)]
async fn set_out_iface_triggers_change() {
    let tunnel = Tunnel::default();
    let (tx, rx) = mpsc::unbounded_channel::<NetEvent>();
    tunnel.attach(tx);
    let react = Arc::new(Counter::default());
    let (stop, stop_rx) = watch::channel(false);
    let task = crate::node::output::spawn(react_loop(
        Box::new(WithManual::new(None, rx)),
        react.clone(),
        stop_rx,
    ));
    tunnel.set(Some("en0"));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(react.suspends.load(Ordering::SeqCst), 1);
    assert_eq!(react.resumes.load(Ordering::SeqCst), 1);
    tunnel.set(Some("en0"));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        react.suspends.load(Ordering::SeqCst),
        1,
        "same name: no event"
    );
    assert_eq!(react.resumes.load(Ordering::SeqCst), 1);
    stop.send_replace(true);
    task.await.unwrap();
}

#[test]
fn direct_path_uses_tunnel_iface() {
    // The direct paths hold a clone of the tunnel handle: a later `set` is seen through it.
    let tunnel = Tunnel::default();
    let direct = tunnel.iface();
    assert!(direct.current().is_none());
    tunnel.set(Some("en0"));
    assert_eq!(direct.current().as_deref(), Some("en0"));
}
