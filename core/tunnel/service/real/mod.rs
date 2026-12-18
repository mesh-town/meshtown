//! The service's own `Runner`; what differs by platform is in one module per platform.
//!
//! Other modules:
//! - `linux` — linux runner parts: `nftables` wall, hold, saved DNS
//! - `linux_hold` — linux runner parts that call the `nftables` wall
//! - `macos` — macOS runner parts: `pf` anchor, hold, saved DNS
//! - `macos_hold` — macOS `pf` wall that the hold record keeps shut
//! - `other` — systems without the service: no filters, no record
//! - `pid` — A process known by pid only
//! - `unix_files` — hold and saved DNS as files in the service data directory
//! - `dns_copy` — pure rules for the saved DNS copy and its put-back
//! - `route` — restores the default route after a service that died
//! - `routes_up` — waits for traffic through the tunnel device before "running"
//! - `runner` — the service's own `Runner`: interface, route memo, tunnel, routes
//! - `stale_dns` — macOS: background put-back of a DNS file left by a dead service
//! - `state_dns` — the DNS in the macOS dynamic store, left by tun2proxy
//! - `stubs` — platform hooks that do nothing outside macOS
//! - `windows` — windows runner parts: filters, registry record, route memo, process handle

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
/// The tunnel's gateway (see `dns::TUN_GATEWAY`). `tproxy-config` sets the default route to it and writes it as
/// the DNS server of the tunnel.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) use crate::tunnel::dns::TUN_GATEWAY;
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
