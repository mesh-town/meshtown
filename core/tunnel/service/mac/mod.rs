//! macOS: the tunnel service as a LaunchDaemon. Each part is its own file.
//!
//! Other modules:
//! - `held_net` — primary interface and router as the hold tunnel sees them
//! - `held_seams` — system calls of the hold tunnel loop on macOS
//! - `install` — installs and removes the service on macOS: plist and system side
//! - `scutil` — the one way the tunnel runs `scutil`: stdin input, timed
//! - `serve_sys` — system calls of the service socket on macOS: the peer of a connection
//! - `wall` — `pf` protection of the VPN apps' traffic while the tunnel is down

pub(in crate::tunnel) mod held_net;
mod held_seams;
pub(crate) mod install;
pub(in crate::tunnel) mod scutil;
pub(in crate::tunnel::service) mod serve_sys;
pub(crate) mod wall;
