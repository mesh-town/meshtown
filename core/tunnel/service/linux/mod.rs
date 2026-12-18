//! The tunnel service on Linux: the parts that differ from macOS. The service is a systemd unit; the loop and the
//! decisions of the installer are in `unix`.
//!
//! Other modules:
//! - `held_seams` — system calls of the hold tunnel loop on Linux
//! - `install` — installs and removes the service on Linux: unit text and system side
//! - `install_sys` — system side of `install` on Linux: service files and `systemctl`
//! - `serve_sys` — system calls of the service socket on Linux: the peer of a connection
//! - `unit` — the systemd unit that starts the tunnel service at boot
//! - `wall` — `nftables` protection of the VPN apps' traffic while the tunnel is down

#[cfg(target_os = "linux")]
mod held_seams;
#[cfg(target_os = "linux")]
pub(crate) mod install;
#[cfg(target_os = "linux")]
mod install_sys;
#[cfg(target_os = "linux")]
pub(in crate::tunnel::service) mod serve_sys;
pub(in crate::tunnel) mod unit;
pub(in crate::tunnel) mod wall;
