//! The part of the tunnel service that macOS and Linux share: the socket loop, the installer's decisions, the hold
//! tunnel and its SOCKS server. What differs by system (the socket calls, the service files, the network) is in
//! the module of that system and is called `sys` here.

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
