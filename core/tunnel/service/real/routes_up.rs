//! The routes into the tunnel: the service waits until the system sends traffic through the tunnel device before
//! it says "running" (and, with the strict mode, before it takes the wall away).

use std::time::Duration;

/// How often the probe runs.
pub(super) const POLL: Duration = Duration::from_millis(20);
/// How long the service waits for the routes.
pub(super) const LIMIT: Duration = Duration::from_secs(10);

/// Runs `probe` every `poll` until it says yes (true) or `limit` has passed (false). The probe runs once at the start.
pub(super) async fn wait_routes(
    mut probe: impl FnMut() -> bool,
    poll: Duration,
    limit: Duration,
) -> bool {
    let start = tokio::time::Instant::now();
    loop {
        if probe() {
            return true;
        }
        let left = limit.saturating_sub(start.elapsed());
        if left.is_zero() {
            return false;
        }
        tokio::time::sleep(poll.min(left)).await;
    }
}

/// One target in each half of the Internet (`0/1` and `128/1`).
#[cfg(any(target_os = "macos", target_os = "linux"))]
const PROBES: [&str; 2] = ["192.0.2.1:9", "1.1.1.1:9"];

/// True when a packet to the far side of each half of the Internet leaves from the tunnel's address. A UDP
/// `connect` sends no packet: it only asks the kernel which route and which source address it would use.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn through_tunnel() -> bool {
    all_through(PROBES.iter().map(|target| source_for(target)))
}

/// True when every source address is the tunnel's own.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn all_through(sources: impl IntoIterator<Item = std::io::Result<std::net::IpAddr>>) -> bool {
    sources.into_iter().all(is_tunnel)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn source_for(target: &str) -> std::io::Result<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(target)?;
    Ok(socket.local_addr()?.ip())
}

/// The source address is the tunnel's own; an error counts as "not yet".
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn is_tunnel(source: std::io::Result<std::net::IpAddr>) -> bool {
    source.is_ok_and(|ip| ip == tun2proxy::TUN_IPV4)
}

#[cfg(test)]
#[path = "routes_up_tests.rs"]
mod tests;
