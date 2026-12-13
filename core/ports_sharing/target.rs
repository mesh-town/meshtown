//! Where a published port leads: the target of a shared connection.
//!
//! What it does: names the place the publishing side connects to (now only a port on this computer) and opens
//! a TCP connection or prepares a UDP socket for it.
//! What it does not do: it does not check rights (`server` does) and does not copy bytes.
//! Links: `server` and `udp::serve` use the target, `announce` probes it.

use std::fmt;
use std::net::{Ipv6Addr, SocketAddr};
use std::time::Duration;

use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

use crate::node::tcp_tune::disable_nagle;

/// Overall deadline of the local connection (both addresses together).
pub const LOCAL_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// The place a published port leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareTarget {
    /// A port on this computer (loopback).
    Local(u16),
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
        }
    }
}

impl ShareTarget {
    /// A TCP connection to the target; `None` if it does not answer in time.
    pub async fn connect_tcp(&self) -> Option<TcpStream> {
        match self {
            ShareTarget::Local(port) => connect_loopback_port(*port).await,
        }
    }

    /// A UDP socket connected to the target.
    pub(crate) async fn connect_udp(&self) -> std::io::Result<UdpSocket> {
        match self {
            ShareTarget::Local(port) => {
                let socket = UdpSocket::bind(("127.0.0.1", 0)).await?;
                socket.connect(("127.0.0.1", *port)).await?;
                Ok(socket)
            }
        }
    }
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
