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

/// True when a packet to the far side of each half of the Internet leaves from the tunnel's address. A UDP
/// `connect` sends no packet: it only asks the kernel which route and which source address it would use.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn through_tunnel() -> bool {
    ["192.0.2.1:9", "1.1.1.1:9"]
        .iter()
        .all(|target| is_tunnel(source_for(target)))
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
