//! What the node prepares before it starts the helper: a fresh control token in a file only the user reads, a free
//! port for the control channel and the arguments of the start.

use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};

use super::args::{HelperArgs, RunSpec};

const TOKEN_FILE: &str = "tunnel.token";
const STATE_FILE: &str = "tunnel.state";

/// A prepared start: what to give the helper and how to talk to it afterwards.
pub(crate) struct Launch {
    pub(crate) args: HelperArgs,
    pub(crate) control: u16,
    pub(crate) token: String,
}

/// The state file the helper writes in `dir`.
pub(crate) fn state_path(dir: &Path) -> PathBuf {
    dir.join(STATE_FILE)
}

/// A start of a run: a new token and a free port; the old token file is replaced.
pub(crate) fn prepare(dir: &Path, socks: u16, parent: u32) -> anyhow::Result<Launch> {
    let token = new_token()?;
    let token_file = dir.join(TOKEN_FILE);
    write_token(&token_file, &token)?;
    let control = free_port()?;
    let spec = RunSpec {
        socks,
        parent,
        state: state_path(dir),
        control,
        token_file,
    };
    Ok(Launch {
        args: HelperArgs::run(spec),
        control,
        token,
    })
}

/// The arguments of `--restore` for the state file in `dir`.
pub(crate) fn prepare_restore(dir: &Path) -> HelperArgs {
    HelperArgs::restore(state_path(dir))
}

/// 32 random bytes as hex.
fn new_token() -> anyhow::Result<String> {
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| anyhow::anyhow!("no random numbers for the token"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Replaces the file: the old one is removed, the new one is created exclusively, without following a link, 0600.
fn write_token(path: &Path, token: &str) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    create_private(path)?.write_all(token.as_bytes())
}

fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    options.open(path)
}

fn free_port() -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}
