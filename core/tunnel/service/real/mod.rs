//! The service's own `Runner`; what differs by platform is in one module per platform.

#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
mod linux;
#[cfg(target_os = "linux")]
pub(in crate::tunnel::service) use linux::settled;
#[cfg(target_os = "linux")]
mod linux_hold;
#[cfg(target_os = "macos")]
pub(in crate::tunnel::service) mod macos;
#[cfg(target_os = "macos")]
mod macos_hold;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod other;
#[cfg(not(windows))]
mod pid;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(in crate::tunnel::service) mod unix_files;
/// The tunnel's gateway: the `--tun-gateway` default of `tun2proxy`. `tproxy-config` sets the default route to it
/// and writes it as the DNS server of the tunnel.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) const TUN_GATEWAY: &str = "10.0.0.1";
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod dns_copy;
#[cfg(target_os = "macos")]
mod route;
mod routes_up;
mod runner;
#[cfg(target_os = "macos")]
mod stale_dns;
#[cfg(target_os = "macos")]
pub(in crate::tunnel::service) mod state_dns;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod stubs;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
use other as platform;
#[cfg(windows)]
use windows as platform;

#[cfg(target_os = "linux")]
pub(crate) use linux::{restore_default_route, restore_stale_dns, stop_held};
#[cfg(target_os = "macos")]
pub(crate) use macos::{restore_stale_dns, stop_held};
#[cfg(not(windows))]
pub(crate) use pid::Process;
#[cfg(target_os = "macos")]
pub(crate) use route::restore_default_route;
#[cfg_attr(not(windows), allow(unused_imports))]
pub(crate) use runner::SystemRunner;
#[cfg(windows)]
pub(crate) use windows::Process;
