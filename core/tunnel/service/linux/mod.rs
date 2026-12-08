//! The tunnel service on Linux: the parts that differ from macOS. The service is a systemd unit; the loop and the
//! decisions of the installer are in `unix`.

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
