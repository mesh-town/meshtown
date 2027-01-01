//! The part of the tunnel service that macOS and Linux share: the socket loop, the installer's decisions, the hold
//! tunnel and its SOCKS server. What differs by system (the socket calls, the service files, the network) is in
//! the module of that system and is called `sys` here.
//!
//! Other modules:
//! - `closed_dir` — checks that only root can change the folder of the service program
//! - `direct` — SOCKS5 server for the hold tunnel: direct out through the physical interface
//! - `held` — the hold tunnel: programs off the list leave through the physical interface
//! - `install` — installs and removes the service on macOS and Linux, as decisions
//! - `launchctl` — `launchctl` with a time limit
//! - `serve` — the service loop: socket, admission, connections, signals
//! - `sys_files` — file and socket calls shared by installers and the service loop
//! - `systemctl` — `systemctl` with a time limit
//! - `timed` — runs a system command with a time limit

pub(in crate::tunnel::service) mod closed_dir;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod direct;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(in crate::tunnel) mod held;
pub(crate) mod install;
#[cfg(any(target_os = "macos", test))]
pub(in crate::tunnel) mod launchctl;
pub(crate) mod serve;
pub(in crate::tunnel::service) mod sys_files;
#[cfg(any(target_os = "linux", test))]
pub(in crate::tunnel) mod systemctl;
pub(in crate::tunnel) mod timed;
