//! Where a published port leads: the target of a shared connection.
//!
//! What it does: names the place the publishing side connects to (a port on this computer or a device on the
//! local network) and opens a TCP connection or prepares a UDP socket for it; a device address is checked first.
//! What it does not do: it does not check rights (`server` does) and does not copy bytes.
//! Links: `server` and `udp::serve` use the target, `announce` probes it.

use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

use crate::exit::is_shareable;
use crate::node::tcp_tune::disable_nagle;

/// Overall deadline of the local connection (both addresses together).
pub const LOCAL_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// The place a published port leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareTarget {
    /// A port on this computer (loopback).
    Local(u16),
    /// A device on the local network: a private IPv4 address with a port.
    Device(SocketAddrV4),
}

/// Changes the address just before the connection. The normal value changes nothing; a test points
/// a private address at a listener on loopback.
pub(crate) type Remap = fn(SocketAddr) -> SocketAddr;

/// The normal `Remap`: the address stays as it is.
pub(crate) fn same_address(addr: SocketAddr) -> SocketAddr {
    addr
}

impl From<u16> for ShareTarget {
    fn from(port: u16) -> ShareTarget {
        ShareTarget::Local(port)
    }
}

impl fmt::Display for ShareTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShareTarget::Local(port) => write!(f, "{port}"),
            ShareTarget::Device(addr) => write!(f, "{addr}"),
        }
    }
}

impl ShareTarget {
    /// Whether the host may connect to the target now. A device is checked at every connection.
    pub(crate) fn is_open(&self) -> bool {
        match self {
            ShareTarget::Local(_) => true,
            ShareTarget::Device(addr) => is_shareable(IpAddr::V4(*addr.ip())),
        }
    }

    /// A TCP connection to the target; `None` if it is closed or does not answer in time.
    pub async fn connect_tcp(&self) -> Option<TcpStream> {
        self.connect_tcp_via(same_address).await
    }

    pub(crate) async fn connect_tcp_via(&self, remap: Remap) -> Option<TcpStream> {
        match self {
            ShareTarget::Local(port) => connect_loopback_port(*port).await,
            ShareTarget::Device(addr) if self.is_open() => {
                connect_device(remap(SocketAddr::V4(*addr))).await
            }
            ShareTarget::Device(_) => None,
        }
    }

    /// A UDP socket connected to the target; an error if the target is closed.
    pub(crate) async fn connect_udp_via(&self, remap: Remap) -> io::Result<UdpSocket> {
        match self {
            ShareTarget::Local(port) => {
                connect_udp_to(([127, 0, 0, 1], 0), ([127, 0, 0, 1], *port).into()).await
            }
            ShareTarget::Device(addr) if self.is_open() => {
                connect_udp_to(([0, 0, 0, 0], 0), remap(SocketAddr::V4(*addr))).await
            }
            ShareTarget::Device(_) => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "address is closed",
            )),
        }
    }
}

async fn connect_udp_to(bind: ([u8; 4], u16), to: SocketAddr) -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind(SocketAddr::from(bind)).await?;
    socket.connect(to).await?;
    Ok(socket)
}

/// A TCP connection to a device; the path is chosen by the system, no interface is bound.
async fn connect_device(addr: SocketAddr) -> Option<TcpStream> {
    let tcp = timeout(LOCAL_CONNECT_TIMEOUT, TcpStream::connect(addr))
        .await
        .ok()?
        .ok()?;
    disable_nagle(&tcp);
    Some(tcp)
}

/// A connection to our own loopback: `127.0.0.1`, on refusal `[::1]`; the deadline is shared.
pub async fn connect_loopback_port(port: u16) -> Option<TcpStream> {
    let both = async {
        let v4 = SocketAddr::from(([127, 0, 0, 1], port));
        if let Ok(tcp) = TcpStream::connect(v4).await {
            disable_nagle(&tcp);
            return Some(tcp);
        }
        let tcp = TcpStream::connect(SocketAddr::from((Ipv6Addr::LOCALHOST, port)))
            .await
            .ok()?;
        disable_nagle(&tcp);
        Some(tcp)
    };
    timeout(LOCAL_CONNECT_TIMEOUT, both).await.ok().flatten()
}

#[cfg(test)]
#[path = "target_tests.rs"]
mod tests;
