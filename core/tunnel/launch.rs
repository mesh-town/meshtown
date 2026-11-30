//! What the node prepares before it starts the helper: a fresh control token in a file only the user reads, a free
//! port for the control channel and the arguments of the start.

use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};

use super::args::{HelperArgs, RunSpec};

const TOKEN_FILE: &str = "tunnel.token";
const APPS_FILE: &str = "tunnel.apps";
const STATE_FILE: &str = "tunnel.state";
const START_ERROR_FILE: &str = "tunnel.start-error";
/// The longest start error that is kept, in characters.
const START_ERROR_MAX: usize = 300;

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

/// The file the helper leaves when it cannot start, next to the state file `state`.
pub(crate) fn start_error_beside(state: &Path) -> PathBuf {
    state.with_file_name(START_ERROR_FILE)
}

/// Records why the helper could not start: one line of at most `START_ERROR_MAX` characters.
pub(crate) fn write_start_error(state: &Path, why: &dyn std::fmt::Display) {
    let line: String = format!("{why}")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(START_ERROR_MAX)
        .collect();
    let path = start_error_beside(state);
    let _ = std::fs::remove_file(&path);
    if let Ok(mut file) = super::state::create_new(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// What the helper said about its failed start, if it did.
pub(crate) fn read_start_error(dir: &Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(start_error_beside(&state_path(dir))).ok()?;
    let mut bytes = Vec::new();
    file.take(1024).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).trim().to_string();
    Some(text).filter(|t| !t.is_empty())
}

/// Takes the token back: a helper that starts later finds nothing to read and does nothing.
pub(crate) fn remove_token(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(TOKEN_FILE));
}

/// A start of a run: a new token and a free port; the old token file and start error are replaced.
/// `apps` is the list of applications that go into the mesh: written to a file for the helper, or no file at all
/// (and no `--apps`) when the list is empty. `hold`: the apps stay offline after the tunnel stops (the service only).
pub(crate) fn prepare(
    dir: &Path,
    socks: u16,
    parent: u32,
    apps: &[String],
    hold: bool,
) -> anyhow::Result<Launch> {
    let _ = std::fs::remove_file(start_error_beside(&state_path(dir)));
    let token = new_token()?;
    let token_file = dir.join(TOKEN_FILE);
    write_token(&token_file, &token)?;
    let control = free_port()?;
    let apps = write_apps(dir, apps)?;
    let spec = RunSpec {
        socks,
        parent,
        state: state_path(dir),
        control,
        token_file,
        apps,
        hold,
    };
    Ok(Launch {
        args: HelperArgs::run(spec),
        control,
        token,
    })
}

/// The application list as a file in `dir` (one entry per line), replacing an older one; `None` for an empty list.
fn write_apps(dir: &Path, apps: &[String]) -> anyhow::Result<Option<PathBuf>> {
    let path = dir.join(APPS_FILE);
    let _ = std::fs::remove_file(&path);
    let lines: Vec<&str> = apps
        .iter()
        .map(|a| a.trim())
        .filter(|a| !a.is_empty())
        .collect();
    if lines.is_empty() {
        return Ok(None);
    }
    create_private(&path)?.write_all(lines.join("\n").as_bytes())?;
    Ok(Some(path))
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
