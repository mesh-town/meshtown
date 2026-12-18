//! The conventional target that selects the UDP gateway inside an exit stream.

/// The conventional target host that selects the UDP gateway. A class E address: it never
/// belongs to the virtual DNS pool (198.18.0.0/15) and the exit never connects to it as a TCP target.
pub const UDPGW_HOST: &str = "240.0.0.1";
/// The conventional target port that selects the UDP gateway.
pub const UDPGW_PORT: u16 = 7300;

/// Whether an exit request names the UDP gateway.
pub fn is_gateway_target(host: &str, port: u16) -> bool {
    host == UDPGW_HOST && port == UDPGW_PORT
}
