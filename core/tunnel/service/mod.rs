//! The tunnel service: one tunnel for the machine, held by a process that runs with system rights, asked through
//! a named pipe that only the system and the users let in at install time can open. This part is the logic and
//! the protocol, without the system calls of the service manager and of the pipe.
//!
//! Other modules:
//! - `args` — arguments of `tunnel-service`: `run`, `install`, `release`, `uninstall`
//! - `command` — entry of the `tunnel-service` subcommand
//! - `fence` — rules of the protection as plain data; a permit outweighs a block
//! - `fence_cond` — filter conditions: addresses, ports and programs
//! - `fence_sys` — the protection in the system: Windows Filtering Platform filters
//! - `fence_watch` — scanner that finds listed programs started after arming
//! - `hold` — the protection record: the program list and the running paths found
//! - `install` — `tunnel-service install` as decisions over an environment
//! - `install_sys` — system side of `install` and of the user list on Windows
//! - `linux/` — the tunnel service on Linux: a systemd unit
//! - `mac/` — the tunnel service on macOS: a LaunchDaemon
//! - `pipe` — one pipe connection: one request line in, one answer line out
//! - `pipe_sys` — the Windows pipe: instances, client pid, accept loop
//! - `policy` — who may use the pipe and which program may be installed
//! - `proto` — wire protocol: one request line, one answer line per connection
//! - `real/` — the service's own `Runner`, one module per platform
//! - `registry` — service values in the Windows registry: user list and others
//! - `scan` — finds running programs the protection has not met yet
//! - `scm` — `tunnel-service run` on Windows: service manager dispatcher and signals
//! - `session` — the one tunnel of the machine and its owner
//! - `unix/` — part shared by macOS and Linux: socket loop, installer, hold tunnel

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
