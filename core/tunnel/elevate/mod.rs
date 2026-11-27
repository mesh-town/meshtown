//! Starting the tunnel helper with administrator rights: the OS asks the user (a password window on macOS, UAC on
//! Windows, polkit on Linux) and the helper then runs detached from the node.

mod command;
mod fake;
mod late;
mod linux;
mod macos;
mod service;
mod service_mac;
#[cfg(target_os = "macos")]
mod service_mac_sys;
#[cfg(windows)]
mod service_sys;
mod system;
mod windows;

#[allow(unused_imports)]
pub(crate) use command::ElevateError;
#[cfg(test)]
pub(crate) use fake::FakeElevate;
#[allow(unused_imports)]
pub(crate) use late::LateRefusal;
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub(crate) use macos::run as admin_run;
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub(crate) use macos::spawn as admin_spawn;
#[allow(unused_imports)]
pub(crate) use service::{ask as service_ask, ServiceStart};
#[allow(unused_imports)]
pub(crate) use system::{Elevate, SystemElevate};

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
