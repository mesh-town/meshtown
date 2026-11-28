//! The system side of `install` on macOS: the files of the service and `launchctl`. Nothing here runs in a test.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::Context;

use super::Env;
use crate::cli::exit::UsageError;
use crate::tunnel::elevate::admin_run;
use crate::tunnel::service::proto::{DATA, HELPER, LABEL, PLIST, SOCKET};

const LAUNCHCTL: &str = "/bin/launchctl";
const DIR_MODE: u32 = 0o755;
const WAIT: Duration = Duration::from_secs(15);

pub(super) struct Sys;

fn launchctl(args: &[&str]) -> anyhow::Result<bool> {
    let status = Command::new(LAUNCHCTL)
        .args(args)
        .output()
        .context("cannot run launchctl")?
        .status;
    Ok(status.success())
}

fn ignore_missing(done: io::Result<()>) -> anyhow::Result<()> {
    match done {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Writes `bytes` to a new file next to `path` (root's, with `mode`) and renames it over `path`.
fn put(path: &str, bytes: &mut dyn io::Read, mode: u32) -> anyhow::Result<()> {
    let tmp = format!("{path}.new");
    ignore_missing(fs::remove_file(&tmp))?;
    if let Some(dir) = Path::new(path).parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&tmp)
        .with_context(|| format!("cannot create {tmp}"))?;
    io::copy(bytes, &mut file)?;
    file.set_permissions(fs::Permissions::from_mode(mode))?;
    chown_root(&file)?;
    file.flush()?;
    file.sync_all()?;
    fs::rename(&tmp, path).with_context(|| format!("cannot replace {path}"))
}

/// Makes the file root's, group wheel.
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
fn secure_dir(dir: &str) -> anyhow::Result<()> {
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

fn same_bytes(a: &str, b: &str) -> io::Result<bool> {
    let (a, b) = (fs::read(a)?, fs::read(b)?);
    Ok(a == b)
}

impl Env for Sys {
    fn is_root(&self) -> bool {
        // SAFETY: `geteuid` has no arguments and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

    fn exe(&self) -> anyhow::Result<String> {
        let exe = std::env::current_exe().context("cannot tell where this program is")?;
        Ok(exe.to_string_lossy().into_owned())
    }

    fn ask_admin(&mut self, argv: &[String]) -> anyhow::Result<()> {
        let exe = std::env::current_exe().context("cannot tell where this program is")?;
        let refused = |e: crate::tunnel::elevate::ElevateError| UsageError(format!("{e}"));
        admin_run(&exe, argv).map_err(|e| refused(e).into())
    }

    fn make_data_dir(&mut self) -> anyhow::Result<()> {
        for dir in super::secured_dirs(DATA) {
            secure_dir(&dir)?;
        }
        Ok(())
    }

    fn users(&mut self) -> anyhow::Result<Vec<String>> {
        super::parse_users(fs::read_to_string(format!("{DATA}/users")))
    }

    fn set_users(&mut self, users: &[String]) -> anyhow::Result<()> {
        let text = users.iter().map(|u| format!("{u}\n")).collect::<String>();
        put(&format!("{DATA}/users"), &mut text.as_bytes(), 0o644)
    }

    fn helper_is(&mut self, exe: &str) -> anyhow::Result<bool> {
        Ok(same_bytes(exe, HELPER).unwrap_or(false))
    }

    fn copy_helper(&mut self, exe: &str) -> anyhow::Result<()> {
        let mut src = File::open(exe).context("cannot read this program")?;
        put(HELPER, &mut src, 0o755)
    }

    fn write_plist(&mut self, text: &str) -> anyhow::Result<()> {
        put(PLIST, &mut text.as_bytes(), 0o644)
    }

    fn loaded(&mut self) -> anyhow::Result<bool> {
        launchctl(&["print", &format!("system/{LABEL}")])
    }

    fn bootout(&mut self) -> anyhow::Result<()> {
        let done = launchctl(&["bootout", &format!("system/{LABEL}")])?;
        anyhow::ensure!(
            done || !self.loaded()?,
            "launchctl could not unload the service"
        );
        ignore_missing(fs::remove_file(SOCKET))
    }

    fn bootstrap(&mut self) -> anyhow::Result<()> {
        let done = launchctl(&["bootstrap", "system", PLIST])?;
        anyhow::ensure!(done, "launchctl could not load the service");
        Ok(())
    }

    fn wait_socket(&mut self) -> anyhow::Result<()> {
        let end = Instant::now() + WAIT;
        while Instant::now() < end {
            if Path::new(SOCKET).exists() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        anyhow::bail!("the service did not come up in {} s", WAIT.as_secs())
    }

    fn wall_open(&mut self) -> anyhow::Result<()> {
        crate::tunnel::service::mac::wall::open()
    }

    fn put_dns_back(&mut self) -> anyhow::Result<()> {
        use crate::tunnel::service::real::{macos::DNS_FILE, state_dns};
        let saved = fs::read_to_string(Path::new(DATA).join(DNS_FILE));
        let saved = saved.ok().and_then(|t| serde_json::from_str(&t).ok());
        match saved {
            Some(dns) => state_dns::put_dns(&dns).context("cannot put the DNS back"),
            None => state_dns::heal().context("cannot heal the DNS keys"),
        }
    }

    fn remove_empty_dir(&mut self, path: &str) -> anyhow::Result<()> {
        // A folder that is not empty is somebody else's too: it stays.
        let _ = fs::remove_dir(path);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> anyhow::Result<()> {
        match Path::new(path).is_dir() {
            true => ignore_missing(fs::remove_dir_all(path)),
            false => ignore_missing(fs::remove_file(path)),
        }
    }
}
