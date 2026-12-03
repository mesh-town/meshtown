//! Start at login on Linux: an XDG autostart `.desktop` file in the user's config directory,
//! or the Background portal inside a Flatpak sandbox.

use std::ffi::OsString;
use std::path::Path;

use meshtown_core::autostart::{
    desktop_entry, desktop_entry_path, desktop_switched_off, AutostartBackend, EntryState,
    FileEntry,
};

use crate::autostart_portal::{mark_path, BusPortal, PortalEntry};

/// The linux start-at-login backend.
pub struct LinuxAutostart;

/// The handle to pass to `meshtown_core::autostart::install`.
pub static AUTOSTART: LinuxAutostart = LinuxAutostart;

impl AutostartBackend for LinuxAutostart {
    fn state(&self) -> Result<EntryState, String> {
        entry()?.state()
    }

    fn enable(&self) -> Result<(), String> {
        entry()?.enable()
    }

    fn disable(&self) -> Result<(), String> {
        entry()?.disable()
    }
}

/// One way to keep the login entry: a file, or the Flatpak portal.
trait LoginEntry {
    fn state(&self) -> Result<EntryState, String>;
    fn enable(&self) -> Result<(), String>;
    fn disable(&self) -> Result<(), String>;
}

impl LoginEntry for FileEntry {
    fn state(&self) -> Result<EntryState, String> {
        FileEntry::state(self)
    }

    fn enable(&self) -> Result<(), String> {
        FileEntry::enable(self)
    }

    fn disable(&self) -> Result<(), String> {
        FileEntry::disable(self)
    }
}

impl LoginEntry for PortalEntry {
    fn state(&self) -> Result<EntryState, String> {
        PortalEntry::state(self)
    }

    fn enable(&self) -> Result<(), String> {
        PortalEntry::enable(self)
    }

    fn disable(&self) -> Result<(), String> {
        PortalEntry::disable(self)
    }
}

/// The entry for this process: the environment and the binary path are read now.
fn entry() -> Result<Box<dyn LoginEntry>, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find the program: {e}"))?;
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let sandbox_file = Path::new("/.flatpak-info").exists();
    if use_portal(&var, sandbox_file) {
        let mark = mark_path(&var)?;
        return Ok(Box::new(PortalEntry::new(mark, Box::new(BusPortal))));
    }
    Ok(Box::new(entry_in(&var, &exe)?))
}

/// Inside a Flatpak sandbox an autostart file has no effect: the portal must carry the request.
fn use_portal(var: &dyn Fn(&str) -> Option<OsString>, sandbox_file: bool) -> bool {
    sandbox_file || var("FLATPAK_ID").is_some_and(|id| !id.is_empty())
}

fn entry_in(var: &dyn Fn(&str) -> Option<OsString>, exe: &Path) -> Result<FileEntry, String> {
    Ok(FileEntry {
        path: desktop_entry_path(var)?,
        text: desktop_entry(exe)?,
        switched_off: desktop_switched_off,
    })
}

#[cfg(test)]
#[path = "autostart_tests.rs"]
mod tests;
