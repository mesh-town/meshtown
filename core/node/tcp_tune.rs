//! TCP socket tuning for the data path: one shared place for what is done on every connection.

use tokio::net::TcpStream;

/// Small exchanges (TLS handshake, HTTP/2 frames) do not wait for
/// a delayed acknowledgment, which saves ~40 ms.
pub fn disable_nagle(tcp: &TcpStream) {
    // The tuning is not required for operation: if it fails, the connection works without it.
    let _ = tcp.set_nodelay(true);
}

/// Limit on bytes that are written to a socket but not yet sent, in bytes.
pub const TCP_UNSENT_LIMIT: u32 = 64 * 1024;

/// Keeps unread bytes out of the kernel send queue: they stay in the flow window of the stream.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn limit_unsent(tcp: &TcpStream) {
    // The limit is not required for operation: if it fails, the connection works without it.
    let _ = socket2::SockRef::from(tcp).set_tcp_notsent_lowat(TCP_UNSENT_LIMIT);
}

/// This system has no unsent-bytes limit: nothing to do.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub fn limit_unsent(_tcp: &TcpStream) {}

#[cfg(test)]
#[path = "tcp_tune_tests.rs"]
mod tests;
