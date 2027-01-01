//! The system side of `install` on Linux: the files of the service and `systemctl`. Nothing here runs in a test.

use std::fs::{self, File};
use std::path::Path;
use std::time::Duration;

use anyhow::Context;

use crate::cli::exit::UsageError;
use crate::tunnel::elevate::admin_run;
use crate::tunnel::service::proto::{DATA, HELPER, SOCKET, UNIT, UNIT_NAME};
use crate::tunnel::service::unix::closed_dir::{
    closed_to_others, folder_of, is_own_copy, make_missing_folders, no_members,
};
use crate::tunnel::service::unix::install::{parse_users, secured_dirs, Env};
use crate::tunnel::service::unix::sys_files::{
    put, remove_dir_if_empty, remove_path, secure_dir, wait_for_socket,
};
use crate::tunnel::service::unix::systemctl::systemctl;
use crate::tunnel::state::remove_if_there;

const WAIT: Duration = Duration::from_secs(15);

pub(super) struct Sys;

fn must(args: &[&str]) -> anyhow::Result<()> {
    anyhow::ensure!(systemctl(args)?, "systemctl {} failed", args.join(" "));
    Ok(())
}

/// Whether the files of this system show nobody in the group; a file that cannot be read does not.
fn group_is_empty(gid: u32) -> bool {
    let read = fs::read_to_string;
    match (read("/etc/group"), read("/etc/passwd")) {
        (Ok(group), Ok(passwd)) => no_members(&group, &passwd, gid),
        _ => false,
    }
}

/// Refuses when others can change the folder of the service program. It needs no root rights.
pub(in crate::tunnel) fn check_helper_dir() -> anyhow::Result<()> {
    closed_to_others(folder_of(HELPER), 0, Path::new("/"), &group_is_empty)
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

    fn check_helper_dir(&mut self) -> anyhow::Result<()> {
        check_helper_dir()
    }

    fn make_data_dir(&mut self) -> anyhow::Result<()> {
        for dir in secured_dirs(DATA, super::install::TOP) {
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
        Ok(is_own_copy(exe, HELPER, 0))
    }

    fn copy_helper(&mut self, exe: &str) -> anyhow::Result<()> {
        let mut src = File::open(exe).context("cannot read this program")?;
        make_missing_folders(folder_of(HELPER))?;
        put(HELPER, &mut src, 0o755)
    }

    fn write_unit(&mut self, text: &str) -> anyhow::Result<()> {
        put(UNIT, &mut text.as_bytes(), 0o644)
    }

    fn loaded(&mut self) -> anyhow::Result<bool> {
        systemctl(&["is-active", "--quiet", UNIT_NAME])
    }

    fn unload(&mut self) -> anyhow::Result<()> {
        let done = systemctl(&["stop", UNIT_NAME])?;
        anyhow::ensure!(
            done || !self.loaded()?,
            "systemctl could not stop the service"
        );
        Ok(remove_if_there(Path::new(SOCKET))?)
    }

    fn load(&mut self) -> anyhow::Result<()> {
        must(&["daemon-reload"])?;
        must(&["enable", UNIT_NAME])?;
        must(&["restart", UNIT_NAME])
    }

    fn wait_socket(&mut self) -> anyhow::Result<()> {
        wait_for_socket(SOCKET, WAIT)
    }

    fn wall_open(&mut self) -> anyhow::Result<()> {
        crate::tunnel::service::linux::wall::open()
    }

    fn put_dns_back(&mut self) -> anyhow::Result<()> {
        use crate::tunnel::service::real::unix_files::DNS_FILE;
        let saved = fs::read_to_string(Path::new(DATA).join(DNS_FILE));
        let Some(saved) = saved.ok().and_then(|t| serde_json::from_str(&t).ok()) else {
            return Ok(());
        };
        crate::tunnel::dns::restore(&saved).context("cannot put the DNS back")
    }

    fn remove_empty_dir(&mut self, path: &str) -> anyhow::Result<()> {
        remove_dir_if_empty(path);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> anyhow::Result<()> {
        if path == UNIT {
            // The link of `enable` goes with the unit; a unit that was never enabled is not an error.
            let _ = systemctl(&["disable", UNIT_NAME]);
            remove_path(path)?;
            return must(&["daemon-reload"]);
        }
        remove_path(path)
    }
}
