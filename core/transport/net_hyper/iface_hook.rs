//! The interface of the node's own sockets while a tunnel is up: UDX/DHT sockets are bound to it
//! through the townjump bind hook, and a change of the name restarts the network side like an OS change.

use crate::iface_bind::{bind_udp_at, OutIface};
use crate::transport::net_hyper::netchange::NetEvent;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{LazyLock, Mutex, PoisonError};
use tokio::sync::mpsc::UnboundedSender;

/// The tunnel's physical interface name plus the line to the network change reaction.
#[derive(Default)]
pub(crate) struct Tunnel {
    iface: OutIface,
    kick: Mutex<Option<UnboundedSender<NetEvent>>>,
}

static TUNNEL: LazyLock<Tunnel> = LazyLock::new(Tunnel::default);

impl Tunnel {
    pub(crate) fn iface(&self) -> OutIface {
        self.iface.clone()
    }

    /// Connects the manual event line (the latest transport wins).
    pub(crate) fn attach(&self, tx: UnboundedSender<NetEvent>) {
        *self.kick.lock().unwrap_or_else(PoisonError::into_inner) = Some(tx);
    }

    /// Sets the name; a changed name raises a manual `Changed` event.
    pub(crate) fn set(&self, name: Option<&str>) {
        if !self.iface.set(name) {
            return;
        }
        let kick = self.kick.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = kick.as_ref() {
            let _ = tx.send(NetEvent::Changed);
        }
    }

    /// Creates a UDP socket for the DHT: bound to the interface when one is set.
    pub(crate) fn bind(&self, addr: SocketAddr) -> io::Result<UdpSocket> {
        bind_udp_at(addr, self.iface.current().as_deref())
    }
}

pub(crate) fn tunnel() -> &'static Tunnel {
    &TUNNEL
}

/// The shared handle of the tunnel interface (for direct paths and the exit).
pub fn tunnel_iface() -> OutIface {
    TUNNEL.iface()
}

/// Sets the physical interface the node's own sockets are bound to; `None` — the system routing table.
pub fn set_out_iface(name: Option<&str>) {
    TUNNEL.set(name);
}

fn hook(addr: SocketAddr) -> io::Result<UdpSocket> {
    TUNNEL.bind(addr)
}

/// Installs the bind hook of the UDX sockets (once per process).
pub(crate) fn install_hook() {
    let _ = townjump_dht_peeroxide::set_bind_hook(hook);
}

#[cfg(test)]
#[path = "iface_hook_tests.rs"]
mod tests;
