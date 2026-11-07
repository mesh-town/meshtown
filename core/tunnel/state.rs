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
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let json = serde_json::to_vec(state).map_err(std::io::Error::other)?;
    create_new(path)?.write_all(&json)
}

/// Creates a file that did not exist: refuses an existing one and a link (0644 on unix).
pub(crate) fn create_new(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o644).custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
    }
    Ok(file)
}

/// Reads the file (the node's side: it sees what the helper recorded).
pub(crate) fn read(path: &Path) -> std::io::Result<TunnelState> {
    let text = std::fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(std::io::Error::other)
}

/// Reads the file for `--restore`, which acts on what it finds. On unix only a file of the same owner as this
/// process is believed: the helper wrote it as root, and a user can only replace it with a file of their own.
pub(crate) fn read_owned(path: &Path) -> std::io::Result<TunnelState> {
    #[cfg(unix)]
    check_owner(path)?;
    read(path)
}

#[cfg(unix)]
fn check_owner(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path)?;
    // SAFETY: geteuid has no arguments and cannot fail.
    let me = unsafe { libc::geteuid() };
    if !meta.is_file() || meta.uid() != me {
        return Err(std::io::Error::other("the state file is not ours"));
    }
    Ok(())
}

/// Unix time now, seconds.
pub(crate) fn now_secs() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map(|d| d.as_secs()).unwrap_or(0)
}
