//! The executable's path of a process on macOS (`proc_pidpath`).

use super::mac_sys;

/// The full path of process `pid`'s executable; `None` if the process is gone or not ours to look at.
pub(super) fn image_of(pid: u32) -> Option<String> {
    mac_sys::path_of(i32::try_from(pid).ok()?)
}
