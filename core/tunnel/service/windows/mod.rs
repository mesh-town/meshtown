//! The tunnel service on Windows: the parts that differ from macOS and Linux. The service runs under the service
//! manager and listens on a named pipe; the protection is a set of Windows Filtering Platform filters.
//!
//! Other modules:
//! - `fence_cond` — filter conditions: addresses, ports and programs
//! - `fence_sys` — the protection in the system: Windows Filtering Platform filters
//! - `fence_watch` — scanner that finds listed programs started after arming
//! - `install_sys` — system side of `install` and of the user list on Windows
//! - `pipe_sys` — the Windows pipe: instances, client pid, accept loop
//! - `registry` — service values in the Windows registry: user list and others
//! - `uninstall_sys` — system side of `uninstall` on Windows
//! - `scm` — `tunnel-service run` on Windows: service manager dispatcher and signals

mod fence_cond;
mod fence_sys;
pub(super) mod fence_watch;
pub(super) mod install_sys;
mod pipe_sys;
pub(super) mod registry;
pub(super) mod scm;
pub(super) mod uninstall_sys;
