//! The service's own `Runner`; what differs by platform is in one module per platform.

#[cfg(target_os = "macos")]
pub(in crate::tunnel::service) mod macos;
#[cfg(target_os = "macos")]
mod macos_hold;
#[cfg(not(any(windows, target_os = "macos")))]
mod other;
#[cfg(not(windows))]
mod pid;
#[cfg(target_os = "macos")]
pub(in crate::tunnel::service) mod unix_files;
/// The tunnel's gateway: the `--tun-gateway` default of `tun2proxy`. `tproxy-config` sets the default route to it
/// and writes it as the DNS server of the tunnel.
#[cfg(target_os = "macos")]
pub(super) const TUN_GATEWAY: &str = "10.0.0.1";
#[cfg(target_os = "macos")]
mod dns_copy;
#[cfg(target_os = "macos")]
mod route;
mod runner;
#[cfg(target_os = "macos")]
mod stale_dns;
#[cfg(target_os = "macos")]
pub(in crate::tunnel::service) mod state_dns;
#[cfg(not(target_os = "macos"))]
mod stubs;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(windows, target_os = "macos")))]
use other as platform;
#[cfg(windows)]
use windows as platform;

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
