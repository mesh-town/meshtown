//! The address of the adapter the copy sets up, its netmask and its gateway. The gateway is also the DNS server
//! that `tproxy-config` writes for the tunnel.
// mesh town: on Linux the adapter takes an address from TEST-NET-1 (192.0.2.0/24), which no home network uses,
// in a /30 network. The upstream default 10.0.0.33/24 overlapped home networks with the same subnet.

use std::net::{IpAddr, Ipv4Addr};

#[cfg(target_os = "linux")]
mod values {
    use super::*;
    pub const IPV4: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 33));
    pub const NETMASK: IpAddr = IpAddr::V4(Ipv4Addr::new(255, 255, 255, 252));
    pub const GATEWAY: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 34));
}

#[cfg(not(target_os = "linux"))]
mod values {
    use super::*;
    pub const IPV4: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 33));
    pub const NETMASK: IpAddr = IpAddr::V4(Ipv4Addr::new(255, 255, 255, 0));
    pub const GATEWAY: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
}

pub use values::{GATEWAY as TUN_GATEWAY, IPV4 as TUN_IPV4, NETMASK as TUN_NETMASK};

/// The arguments of `tproxy_setup` with the addresses of the device, so the route and the DNS server it sets
/// match the device. `general_run_async_with_router` starts from this.
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub fn tproxy_args() -> tproxy_config::TproxyArgs {
    tproxy_config::TproxyArgs::new()
        .tun_ip(TUN_IPV4)
        .tun_netmask(TUN_NETMASK)
        .tun_gateway(TUN_GATEWAY)
}
