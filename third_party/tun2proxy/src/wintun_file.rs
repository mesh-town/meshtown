//! Where `wintun.dll` is loaded from. A short name makes Windows search for the file in several folders, so the
//! load uses the full path next to the program.

use std::path::{Path, PathBuf};

/// The path of `wintun.dll` in the folder of the program `exe`.
pub(crate) fn beside(exe: &Path) -> PathBuf {
    exe.with_file_name("wintun.dll")
}

/// The path of `wintun.dll` next to the program that runs now.
#[cfg(windows)]
pub(crate) fn path() -> std::io::Result<PathBuf> {
    std::env::current_exe().map(|exe| beside(&exe))
}

#[cfg(test)]
#[path = "wintun_file_tests.rs"]
mod tests;
