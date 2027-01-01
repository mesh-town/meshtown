//! The tunnel service: one tunnel for the machine, held by a process that runs with system rights, asked through
//! a named pipe that only the system and the users let in at install time can open. This part is the logic and
//! the protocol, without the system calls of the service manager and of the pipe.
//!
//! Other modules:
//! - `args` — arguments of `tunnel-service`: `run`, `install`, `release`, `uninstall`
//! - `caller` — who sends a request: the process and its user
//! - `command` — entry of the `tunnel-service` subcommand
//! - `fence` — rules of the protection as plain data; a permit outweighs a block
//! - `hold` — the protection record: the program list and the running paths found
//! - `install` — `tunnel-service install` as decisions over an environment
//! - `log_file` — the log file of the service: its stderr, kept under a size cap
//! - `linux/` — the tunnel service on Linux: a systemd unit
//! - `mac/` — the tunnel service on macOS: a LaunchDaemon
//! - `pipe` — one pipe connection: one request line in, one answer line out
//! - `policy` — who may use the pipe and which program may be installed
//! - `proto` — wire protocol: one request line, one answer line per connection
//! - `real/` — the service's own `Runner`, one module per platform
//! - `scan` — finds running programs the protection has not met yet
//! - `session` — the one tunnel of the machine and its owner (`session_runner.rs`: the `Runner` trait and its types)
//! - `uninstall` — `tunnel-service uninstall` as decisions over an environment
//! - `unix/` — part shared by macOS and Linux: socket loop, installer, hold tunnel
//! - `windows/` — the tunnel service on Windows: service manager, named pipe, filters, registry

// The service runs on Windows, macOS and Linux: what only the other one uses (the pipe, the installer) stays for the tests.
#![cfg_attr(not(windows), allow(dead_code))]

pub(crate) mod args;
pub(crate) mod caller;
pub(crate) mod command;
pub(crate) mod fence;
pub(crate) mod hold;
pub(crate) mod install;
#[cfg(any(target_os = "linux", test))]
pub(in crate::tunnel) mod linux;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(super) mod log_file;
#[cfg(target_os = "macos")]
pub(in crate::tunnel) mod mac;
pub(crate) mod pipe;
pub(crate) mod policy;
pub(crate) mod proto;
pub(crate) mod real;
pub(crate) mod scan;
pub(crate) mod session;
pub(crate) mod uninstall;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(in crate::tunnel) mod unix;
#[cfg(windows)]
mod windows;

pub(crate) use command::run_command;
#[cfg(windows)]
pub(crate) use windows::install_sys::program_files;
