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

use super::gate::{LookupGate, LookupPlace};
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

/// The three steps that touch the system (the address check, the name lookup and the connection) and the
/// places for lookups.
#[derive(Clone)]
pub(crate) struct SiteIo {
    pub(crate) allowed: Allowed,
    pub(crate) lookup: Lookup,
    pub(crate) connect: Connect,
    pub(crate) gate: LookupGate,
}

impl SiteIo {
    /// The address check of the exit, the system resolver and a plain TCP connection.
    pub(crate) fn normal() -> SiteIo {
        SiteIo {
            allowed: Arc::new(is_site_address),
            lookup: Arc::new(|name| Box::pin(system_lookup(name))),
            connect: Arc::new(|addr| Box::pin(connect_tcp(addr))),
            gate: LookupGate::shared(),
        }
    }
}

async fn connect_tcp(addr: SocketAddr) -> io::Result<TcpStream> {
    let tcp = TcpStream::connect(addr).await?;
    disable_nagle(&tcp);
    Ok(tcp)
}

/// A connection to `port` of the site `name`, or the state the failure leaves in the table. The caller has
/// found `name` in the table: nothing else may be looked up. Waits for a place for the lookup: for the
/// own check of the host.
pub(crate) async fn reach_site(io: &SiteIo, name: &str, port: u16) -> Result<TcpStream, SiteState> {
    reach_site_within(io, name, port, SITE_DEADLINE).await
}

/// Like `reach_site`, but `None` at once when all places for lookups are in use: for a guest's request.
pub(crate) async fn reach_site_if_free(
    io: &SiteIo,
    name: &str,
    port: u16,
) -> Option<Result<TcpStream, SiteState>> {
    let place = io.gate.try_take()?;
    Some(reach_in_place(io, name, port, SITE_DEADLINE, place).await)
}

/// The path of the host's own check: waits for a place first, then asks `row` for the row to check. No row
/// left — the place is given back and nothing is looked up.
pub(crate) async fn reach_next_row(
    io: &SiteIo,
    row: impl FnOnce() -> Option<(String, u16)>,
) -> Option<(String, u16, Result<TcpStream, SiteState>)> {
    let place = io.gate.take().await;
    let (name, port) = row()?;
    let found = reach_in_place(io, &name, port, SITE_DEADLINE, place).await;
    Some((name, port, found))
}

/// `reach_site` with the length of the shared deadline given.
async fn reach_site_within(
    io: &SiteIo,
    name: &str,
    port: u16,
    total: Duration,
) -> Result<TcpStream, SiteState> {
    let place = io.gate.take().await;
    reach_in_place(io, name, port, total, place).await
}

/// The path with a place held. The lookup runs as its own task and owns the place: the place is free when
/// the lookup ends, not when the deadline ends.
async fn reach_in_place(
    io: &SiteIo,
    name: &str,
    port: u16,
    total: Duration,
    place: LookupPlace,
) -> Result<TcpStream, SiteState> {
    let deadline = Instant::now() + total;
    let lookup = (io.lookup)(name.to_string());
    let task = crate::node::output::spawn(async move {
        let found = lookup.await;
        drop(place);
        found
    });
    let ips = match timeout(total, task).await {
        Ok(Ok(Ok(ips))) if !ips.is_empty() => ips,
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
