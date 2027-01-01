//! Filesystem probes for `ConfigState`: the directory write probe and the read-only check of the settings file.
//! A child module of `state`.

use std::path::{Path, PathBuf};

use crate::config::config_file::create_private_dir;

pub(super) fn probe_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Trial creation of a file in the directory — with one recovery attempt (recreate on
/// `AlreadyExists`, create the directory on `NotFound`), then deletes the trial file.
pub(super) fn probe_write(dir: &Path) -> Result<(), String> {
    let probe_path = dir.join(format!(".config.json.probe-{}", std::process::id()));
    let mut result = probe_create(&probe_path);
    if let Err(e) = &result {
        match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                let _ = std::fs::remove_file(&probe_path);
                result = probe_create(&probe_path);
            }
            std::io::ErrorKind::NotFound => {
                let _ = create_private_dir(dir);
                result = probe_create(&probe_path);
            }
            _ => {}
        }
    }
    match result {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe_path);
            Ok(())
        }
        Err(e) => Err(format!(
            "saving unavailable: directory {} doesn't accept writes: {e}",
            dir.display()
        )),
    }
}

fn probe_create(path: &Path) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path).map(|_| ())
}

pub(super) fn file_is_readonly(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|md| md.permissions().readonly())
        .unwrap_or(false)
}

#[cfg(all(test, unix))]
#[path = "state_probe_tests.rs"]
mod tests;
