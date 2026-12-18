//! The owner of a connection: the program behind a local address and port. Windows, macOS and Linux; elsewhere nobody is found.
//!
//! Other modules:
//! - `linux_table` — linux socket tables and process list: the program behind a local end
//! - `mac_image` — executable path of a process on macOS
//! - `mac_sys` — the `libproc` calls; the only `unsafe` of the macOS owner lookup
//! - `mac_table` — sockets of all processes on macOS: the process behind a local end
//! - `pick` — chooses the row of a connection table, apart from system calls
//! - `system` — `SystemOwners`: asks the system for the program behind a connection
//! - `win_image` — executable path of a process, with a short cache by process id
//! - `win_table` — windows connection tables: the process behind a local end

#[cfg(any(target_os = "linux", all(test, unix)))]
mod linux_table;
#[cfg(target_os = "macos")]
mod mac_image;
#[cfg(target_os = "macos")]
mod mac_sys;
#[cfg(target_os = "macos")]
mod mac_table;
mod pick;
mod system;
#[cfg(windows)]
pub(crate) mod win_image;
#[cfg(windows)]
mod win_table;

pub(crate) use system::SystemOwners;
