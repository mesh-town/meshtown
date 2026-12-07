//! Starting the tunnel helper with administrator rights: the OS asks the user (UAC on Windows, polkit on Linux; the
//! password window on macOS only installs the service) and the helper then runs detached from the node.

mod command;
mod fake;
mod late;
// The direct start (`pkexec` on the helper) has no caller on Linux now: the service starts the tunnel.
#[cfg_attr(target_os = "linux", allow(dead_code))]
mod linux;
mod macos;
mod service;
#[cfg(windows)]
mod service_sys;
mod service_unix;
#[cfg(target_os = "linux")]
mod service_unix_linux;
#[cfg(target_os = "macos")]
mod service_unix_mac;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod service_unix_sys;
mod system;
mod windows;

pub(crate) use command::ElevateError;
#[cfg(test)]
pub(crate) use fake::FakeElevate;
pub(crate) use late::LateRefusal;
#[cfg(target_os = "linux")]
pub(crate) use linux::run as admin_run;
#[cfg(target_os = "macos")]
pub(crate) use macos::run as admin_run;
#[cfg(target_os = "macos")]
pub(crate) use macos::spawn as admin_spawn;
pub(crate) use service::ask as service_ask;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(crate) use service::ServiceStart;
pub(crate) use system::Elevate;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) use system::SystemElevate;

#[cfg(test)]
#[path = "command_tests.rs"]
mod command_tests;
#[cfg(test)]
#[path = "late_tests.rs"]
mod late_tests;
#[cfg(test)]
#[path = "linux_tests.rs"]
mod linux_tests;
#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
#[cfg(all(test, target_os = "windows"))]
#[path = "windows_tests.rs"]
mod windows_tests;
