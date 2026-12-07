//! The system side of `install` on macOS: the files of the service and `launchctl`. Nothing here runs in a test.

use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;

use crate::cli::exit::UsageError;
use crate::tunnel::elevate::admin_run;
use crate::tunnel::service::proto::{DATA, HELPER, LABEL, PLIST, SOCKET};
use crate::tunnel::service::unix::install::{parse_users, secured_dirs, Env};
use crate::tunnel::service::unix::sys_files::{
    put, remove_dir_if_empty, remove_path, same_bytes, secure_dir, wait_for_socket,
};
use crate::tunnel::state::remove_if_there;

const LAUNCHCTL: &str = "/bin/launchctl";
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
        for dir in secured_dirs(DATA, super::TOP) {
            secure_dir(&dir)?;
        }
        Ok(())
    }

    fn users(&mut self) -> anyhow::Result<Vec<String>> {
        parse_users(fs::read_to_string(format!("{DATA}/users")))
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

    fn write_unit(&mut self, text: &str) -> anyhow::Result<()> {
        put(PLIST, &mut text.as_bytes(), 0o644)
    }

    fn loaded(&mut self) -> anyhow::Result<bool> {
        launchctl(&["print", &format!("system/{LABEL}")])
    }

    fn unload(&mut self) -> anyhow::Result<()> {
        let done = launchctl(&["bootout", &format!("system/{LABEL}")])?;
        anyhow::ensure!(
            done || !self.loaded()?,
            "launchctl could not unload the service"
        );
        Ok(remove_if_there(Path::new(SOCKET))?)
    }

    fn load(&mut self) -> anyhow::Result<()> {
        let done = launchctl(&["bootstrap", "system", PLIST])?;
        anyhow::ensure!(done, "launchctl could not load the service");
        Ok(())
    }

    fn wait_socket(&mut self) -> anyhow::Result<()> {
        wait_for_socket(SOCKET, WAIT)
    }

    fn wall_open(&mut self) -> anyhow::Result<()> {
        crate::tunnel::service::mac::wall::open()
    }

    fn put_dns_back(&mut self) -> anyhow::Result<()> {
        use crate::tunnel::service::real::{state_dns, unix_files::DNS_FILE};
        let saved = fs::read_to_string(Path::new(DATA).join(DNS_FILE));
        let saved = saved.ok().and_then(|t| serde_json::from_str(&t).ok());
        state_dns::dns_back(saved, state_dns::put_dns, state_dns::heal)
            .context("cannot put the DNS back")
    }

    fn remove_empty_dir(&mut self, path: &str) -> anyhow::Result<()> {
        remove_dir_if_empty(path);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> anyhow::Result<()> {
        remove_path(path)
    }
}
