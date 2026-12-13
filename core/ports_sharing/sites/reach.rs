//! Reaching a site from the host: look the name up, drop the closed addresses, connect to the rest.
//!
//! What it does: one lookup of a name that is in the table, an address check of each answer and a TCP
//! connection to a `SocketAddr` taken from the answer. The three steps are values in `SiteIo`, so a test can
//! replace them. One deadline covers the lookup and the connections.
//! What it does not do: it does not check a right and does not know the table. The name goes only to the
//! lookup; the connection gets an address.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::time::timeout;

use super::types::SiteState;
use crate::exit::{connect_in_order, is_site_address, system_lookup};
use crate::node::tcp_tune::disable_nagle;
use crate::transport::net::BoxFuture;

/// The lookup and the connection together take this long.
pub(crate) const SITE_DEADLINE: Duration = Duration::from_secs(8);
/// An attempt on one address takes this long, unless it is the last one.
const SITE_ATTEMPT: Duration = Duration::from_secs(3);

type Allowed = Arc<dyn Fn(IpAddr) -> bool + Send + Sync>;
type Lookup = Arc<dyn Fn(String) -> BoxFuture<'static, io::Result<Vec<IpAddr>>> + Send + Sync>;
type Connect = Arc<dyn Fn(SocketAddr) -> BoxFuture<'static, io::Result<TcpStream>> + Send + Sync>;

/// The three steps that touch the system: the address check, the name lookup and the connection.
#[derive(Clone)]
pub(crate) struct SiteIo {
    pub(crate) allowed: Allowed,
    pub(crate) lookup: Lookup,
    pub(crate) connect: Connect,
}

impl SiteIo {
    /// The address check of the exit, the system resolver and a plain TCP connection.
    pub(crate) fn normal() -> SiteIo {
        SiteIo {
            allowed: Arc::new(is_site_address),
            lookup: Arc::new(|name| Box::pin(system_lookup(name))),
            connect: Arc::new(|addr| Box::pin(connect_tcp(addr))),
        }
    }
}

async fn connect_tcp(addr: SocketAddr) -> io::Result<TcpStream> {
    let tcp = TcpStream::connect(addr).await?;
    disable_nagle(&tcp);
    Ok(tcp)
}

/// A connection to `port` of the site `name`, or the state the failure leaves in the table. The caller has
/// found `name` in the table: nothing else may be looked up.
pub(crate) async fn reach_site(io: &SiteIo, name: &str, port: u16) -> Result<TcpStream, SiteState> {
    reach_site_within(io, name, port, SITE_DEADLINE).await
}

/// `reach_site` with the length of the shared deadline given.
async fn reach_site_within(
    io: &SiteIo,
    name: &str,
    port: u16,
    total: Duration,
) -> Result<TcpStream, SiteState> {
    let deadline = Instant::now() + total;
    let answer = timeout(total, (io.lookup)(name.to_string())).await;
    let ips = match answer {
        Ok(Ok(ips)) if !ips.is_empty() => ips,
        _ => return Err(SiteState::NoAnswer),
    };
    let open = |ip: &IpAddr| (io.allowed)(*ip);
    let addrs: Vec<SocketAddr> = ips
        .into_iter()
        .filter(open)
        .map(|ip| SocketAddr::new(ip, port))
        .collect();
    if addrs.is_empty() {
        return Err(SiteState::ClosedAddress);
    }
    let connect = |addr| (io.connect)(addr);
    let tcp = connect_in_order(&addrs, deadline, SITE_ATTEMPT, &connect).await;
    tcp.map_err(|_| SiteState::NoAnswer)
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
