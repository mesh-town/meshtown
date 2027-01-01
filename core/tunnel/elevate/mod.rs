//! Starting the tunnel helper with administrator rights: the OS asks the user (UAC on Windows, polkit on Linux; the
//! password window on macOS only installs the service) and the helper then runs detached from the node.
//!
//! Other modules:
//! - `auth_plan` — pure parts of the macOS Authorization Services path
//! - `command` — pure parts of elevation: command lines, quoting, OS failure mapping
//! - `fake` — stand-in for `SystemElevate` in tests of the helper start
//! - `late` — A refusal that comes after `spawn_helper` returned
//! - `linux` — linux elevation: as is for root, else `pkexec`
//! - `macos` — macOS elevation: the Authorization Services password window
//! - `macos_auth` — macOS Authorization Services call, shown by the app itself
//! - `macos_prompt` — macOS password window in a child process of the node
//! - `prompt_child` — child process that waits for a password window
//! - `service` — windows: asks the tunnel service through its named pipe
//! - `service_sys` — system calls of `service`: service manager, pipe, process token
//! - `service_unix` — unix: asks the tunnel service through its local socket
//! - `service_unix_linux` — linux part of `service_unix_sys`: systemd and polkit window
//! - `service_unix_mac` — macOS part of `service_unix_sys`: daemon manager and window
//! - `service_unix_sys` — system calls of `service_unix`: socket, peer credentials, daemon manager
//! - `system` — the elevation trait and its implementation for the running system
//! - `terminal` — service start from a terminal (`vpn on` on Linux), with `sudo` install
//! - `windows` — windows elevation: `ShellExecuteExW` with the `runas` verb

mod auth_plan;
mod command;
mod fake;
mod late;
mod linux;
mod macos;
#[cfg(target_os = "macos")]
mod macos_auth;
#[cfg(target_os = "macos")]
mod macos_prompt;
#[cfg(unix)]
mod prompt_child;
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
mod terminal;
mod windows;

#[cfg(unix)]
pub(crate) use command::shell_quote;
pub(crate) use command::ElevateError;
#[cfg(test)]
pub(crate) use fake::FakeElevate;
pub(crate) use late::LateRefusal;
#[cfg(target_os = "linux")]
pub(crate) use linux::run as admin_run;
#[cfg(target_os = "macos")]
pub(crate) use macos::run as admin_run;
#[cfg(target_os = "macos")]
pub(crate) use macos::spawn_install as admin_spawn_install;
#[cfg(target_os = "macos")]
pub(crate) use macos_prompt::run_prompt;
pub(crate) use service::ask as service_ask;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(crate) use service::ServiceStart;
#[cfg(windows)]
pub(crate) use service_sys::{service_installed, user_of};
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) use service_unix_sys::service_installed;
pub(crate) use system::Elevate;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) use system::SystemElevate;
#[cfg(target_os = "linux")]
pub(crate) use terminal::ensure_service;

#[cfg(test)]
#[path = "auth_plan_tests.rs"]
mod auth_plan_tests;
#[cfg(test)]
#[path = "command_tests.rs"]
mod command_tests;
#[cfg(test)]
#[path = "late_tests.rs"]
mod late_tests;
#[cfg(test)]
#[path = "linux_tests.rs"]
mod linux_tests;
#[cfg(all(test, target_os = "macos"))]
#[path = "macos_prompt_tests.rs"]
mod macos_prompt_tests;
#[cfg(all(test, unix))]
#[path = "prompt_child_tests.rs"]
mod prompt_child_tests;
#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
#[cfg(all(test, target_os = "windows"))]
#[path = "windows_tests.rs"]
mod windows_tests;
