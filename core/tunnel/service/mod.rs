//! The tunnel service: one tunnel for the machine, held by a process that runs with system rights, asked through
//! a named pipe that only the system and the users let in at install time can open. This part is the logic and
//! the protocol, without the system calls of the service manager and of the pipe.

// The service runs on Windows, macOS and Linux: what only the other one uses (the pipe, the installer) stays for the tests.
#![cfg_attr(not(windows), allow(dead_code))]

pub(crate) mod args;
pub(crate) mod command;
pub(crate) mod fence;
#[cfg(windows)]
mod fence_cond;
#[cfg(windows)]
mod fence_sys;
#[cfg(windows)]
mod fence_watch;
pub(crate) mod hold;
pub(crate) mod install;
#[cfg(windows)]
mod install_sys;
#[cfg(any(target_os = "linux", test))]
pub(in crate::tunnel) mod linux;
#[cfg(target_os = "macos")]
pub(in crate::tunnel) mod mac;
pub(crate) mod pipe;
#[cfg(windows)]
mod pipe_sys;
pub(crate) mod policy;
pub(crate) mod proto;
pub(crate) mod real;
#[cfg(windows)]
mod registry;
pub(crate) mod scan;
#[cfg(windows)]
mod scm;
pub(crate) mod session;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(in crate::tunnel) mod unix;

pub(crate) use command::run_command;
