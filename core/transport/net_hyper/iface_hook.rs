//! The interface of the node's own sockets while a tunnel is up: UDX/DHT sockets are bound to it
//! through the townjump bind hook; the exit, the direct paths and the DoH resolver read the same handle.

use crate::iface_bind::{bind_udp_at, OutIface};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::LazyLock;

/// The tunnel's physical interface name.
#[derive(Default)]
pub(crate) struct Tunnel {
    iface: OutIface,
}

static TUNNEL: LazyLock<Tunnel> = LazyLock::new(Tunnel::default);

impl Tunnel {
    pub(crate) fn iface(&self) -> OutIface {
        self.iface.clone()
    }

    pub(crate) fn set(&self, name: Option<&str>) {
        self.iface.set(name);
    }

    /// Creates a UDP socket for the DHT: bound to the interface when one is set.
    pub(crate) fn bind(&self, addr: SocketAddr) -> io::Result<UdpSocket> {
        bind_udp_at(addr, self.iface.current().as_deref())
    }
}

/// The shared handle of the tunnel interface (for direct paths, the exit and the resolver).
pub fn tunnel_iface() -> OutIface {
    TUNNEL.iface()
}

/// Sets the physical interface the node's own sockets are bound to; `None` — the system routing table.
/// It acts on sockets created after the call; the main DHT sockets are created once, so the caller
/// restarts the transport after changing the name.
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

/// Tests that set the process-wide name take this first: they would see each other's value.
#[cfg(test)]
pub(crate) static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[cfg(test)]
#[path = "iface_hook_tests.rs"]
mod tests;
