//! The state file: what the helper changed, so that the node can see the tunnel and `--restore` can put the DNS
//! back after a crash. The helper (root) writes it into the node's data directory; it holds no secrets and is
//! readable by the user.

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The DNS settings as they were before the tunnel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data")]
pub(crate) enum DnsBackup {
    /// Nothing to put back (the tunnel's DNS lives on its own adapter).
    None,
    /// macOS: the DNS servers of every network service; an empty list means "automatic".
    Services(Vec<ServiceDns>),
    /// Linux: the content of `/etc/resolv.conf`.
    ResolvConf(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ServiceDns {
    pub(crate) service: String,
    pub(crate) servers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TunnelState {
    /// The helper's process id.
    pub(crate) pid: u32,
    /// The physical interface the node's own traffic leaves through.
    pub(crate) iface: String,
    pub(crate) dns: DnsBackup,
    /// Unix time of the start, seconds.
    pub(crate) started: u64,
}

/// Writes the file: the old one is removed, the new one is created exclusively and without following a link, so a
/// link planted in the directory is never written through.
pub(crate) fn write(path: &Path, state: &TunnelState) -> std::io::Result<()> {
    remove_if_there(path)?;
    let json = serde_json::to_vec(state).map_err(std::io::Error::other)?;
    create_new(path, PUBLIC)?.write_all(&json)
}

/// The mode of a file that the node (another user) may read.
pub(crate) const PUBLIC: u32 = 0o644;
/// The mode of a file that only its owner may read.
pub(crate) const PRIVATE: u32 = 0o600;

/// Removes the file; one that is not there is fine.
pub(crate) fn remove_if_there(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Creates a file that did not exist: refuses an existing one and a link. On unix the file gets `mode`, whatever
/// the umask says.
pub(crate) fn create_new(path: &Path, mode: u32) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode).custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    Ok(file)
}

/// Reads the file (the node's side: it sees what the helper recorded).
// The node's side; the helper itself reads through `read_owned`.
pub(crate) fn read(path: &Path) -> std::io::Result<TunnelState> {
    let text = std::fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(std::io::Error::other)
}

/// Reads the file for `--restore`, which acts on what it finds. On unix the file is opened once, without following
/// a link, and its type and owner are checked on that open descriptor, which is also what is read: only a file of
/// the same owner as this process is believed (the helper wrote it as root; a user can only put a file of their own
/// in its place), and swapping the path between the check and the read changes nothing.
pub(crate) fn read_owned(path: &Path) -> std::io::Result<TunnelState> {
    #[cfg(unix)]
    {
        use std::io::Read;
        let mut file = open_nofollow(path)?;
        check_owner(&file)?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        serde_json::from_str(&text).map_err(std::io::Error::other)
    }
    #[cfg(not(unix))]
    read(path)
}

#[cfg(unix)]
fn open_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

/// Whether a file of this kind and owner is believed by a process running as `me`.
#[cfg(unix)]
pub(crate) fn owner_trusted(is_file: bool, owner: u32, me: u32) -> bool {
    is_file && owner == me
}

#[cfg(unix)]
fn check_owner(file: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let meta = file.metadata()?;
    // SAFETY: geteuid has no arguments and cannot fail.
    let me = unsafe { libc::geteuid() };
    match owner_trusted(meta.is_file(), meta.uid(), me) {
        true => Ok(()),
        false => Err(std::io::Error::other("the state file is not ours")),
    }
}

/// Unix time now, seconds.
#[cfg(test)]
pub(crate) use crate::clock::unix_secs as now_secs;
