//! The file and socket calls that the installers and the service loop of macOS and Linux share. Nothing here runs
//! in a test of the decisions.

use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Context;
use tokio::net::UnixListener;

use crate::tunnel::state::{create_new, remove_if_there};

/// The mode of the folders of the service: root's, nobody else may write.
const DIR_MODE: u32 = 0o755;
/// The mode of the socket file: anybody may connect, the service decides who is let in.
const SOCKET_MODE: u32 = 0o666;

/// The socket at `path`: a file left by an earlier run is removed first; anybody may connect.
pub(in crate::tunnel::service) fn bind(path: &Path) -> io::Result<UnixListener> {
    remove_if_there(path)?;
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(SOCKET_MODE))?;
    Ok(listener)
}

pub(in crate::tunnel::service) fn ignore_missing(done: io::Result<()>) -> anyhow::Result<()> {
    match done {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Writes `bytes` to a new file next to `path` (root's, with `mode`) and renames it over `path`.
pub(in crate::tunnel::service) fn put(
    path: &str,
    bytes: &mut dyn io::Read,
    mode: u32,
) -> anyhow::Result<()> {
    let tmp = format!("{path}.new");
    remove_if_there(Path::new(&tmp))?;
    if let Some(dir) = Path::new(path).parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut file =
        create_new(Path::new(&tmp), mode).with_context(|| format!("cannot create {tmp}"))?;
    io::copy(bytes, &mut file)?;
    chown_root(&file)?;
    file.flush()?;
    file.sync_all()?;
    fs::rename(&tmp, path).with_context(|| format!("cannot replace {path}"))
}

/// Makes the file root's, group root or wheel.
fn chown_root(file: &File) -> anyhow::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: the descriptor belongs to `file`, which is open for the whole call.
    let done = unsafe { libc::fchown(file.as_raw_fd(), 0, 0) };
    match done {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()).context("cannot give the file to root"),
    }
}

/// Makes `dir` exist as root's folder with mode 0755; a link in its place is refused.
pub(in crate::tunnel::service) fn secure_dir(dir: &str) -> anyhow::Result<()> {
    match fs::create_dir(dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => {
            return Err(e).with_context(|| format!("cannot create {dir}"))
        }
        _ => {}
    }
    anyhow::ensure!(fs::symlink_metadata(dir)?.is_dir(), "{dir} is not a folder");
    let folder = File::open(dir)?;
    folder.set_permissions(fs::Permissions::from_mode(DIR_MODE))?;
    chown_root(&folder)
}

pub(in crate::tunnel::service) fn same_bytes(a: &str, b: &str) -> io::Result<bool> {
    let (a, b) = (fs::read(a)?, fs::read(b)?);
    Ok(a == b)
}

/// Removes a file or a folder with all in it; one that is not there is not an error.
pub(in crate::tunnel::service) fn remove_path(path: &str) -> anyhow::Result<()> {
    match Path::new(path).is_dir() {
        true => ignore_missing(fs::remove_dir_all(path)),
        false => Ok(remove_if_there(Path::new(path))?),
    }
}

/// Removes a folder only when it is empty; a folder with something in it is somebody else's too and stays.
pub(in crate::tunnel::service) fn remove_dir_if_empty(path: &str) {
    let _ = fs::remove_dir(path);
}

/// Waits up to `limit` for the socket file at `path`.
pub(in crate::tunnel::service) fn wait_for_socket(
    path: &str,
    limit: Duration,
) -> anyhow::Result<()> {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if Path::new(path).exists() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    anyhow::bail!("the service did not come up in {} s", limit.as_secs())
}

/// Calls `f` until it gives `true`, looking at most once per `step` for up to `limit`; the first look is at once.
pub(in crate::tunnel::service) fn wait_until(
    limit: Duration,
    step: Duration,
    mut f: impl FnMut() -> bool,
) -> bool {
    let end = Instant::now() + limit;
    loop {
        if f() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(step);
    }
}

/// Calls `f` up to `tries` times with `pause` between the calls; gives the first success or the last error.
pub(in crate::tunnel::service) fn retry<T>(
    tries: u32,
    pause: Duration,
    mut f: impl FnMut() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut last = f();
    for _ in 1..tries {
        if last.is_ok() {
            break;
        }
        std::thread::sleep(pause);
        last = f();
    }
    last
}

#[cfg(test)]
#[path = "sys_files_tests.rs"]
mod tests;
