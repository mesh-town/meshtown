//! `tunnel-service install`, as decisions over an environment: where the program may be installed from, what to
//! do with the service that is already there, and in which order. The calls of the service manager and of the
//! registry are in `windows/install_sys.rs`; here is only what a test can run on any system.

#![cfg_attr(not(windows), allow(dead_code))]

use anyhow::Context;

use super::policy::{is_account_sid, merge_users, under};
use crate::cli::exit::UsageError;

/// What the service manager says about the service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Svc {
    Absent,
    Stopped,
    /// Running, or on its way up.
    Running,
}

/// What is to be done with the process of the service once its settings are written.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Nothing,
    Start,
    /// The running service reads its users again; the process and the tunnels in it stay.
    Reload,
}

/// A running service that already lets the user in is left alone. For a new user it is told to read its users
/// again (`Reload`): a restart would take down the tunnel of whoever is using it. A restart is only the way
/// out for a service that refuses the reload.
pub(crate) fn next_step(svc: Svc, known_user: bool) -> Next {
    match (svc, known_user) {
        (Svc::Running, true) => Next::Nothing,
        (Svc::Running, false) => Next::Reload,
        (Svc::Absent | Svc::Stopped, _) => Next::Start,
    }
}

/// The world `install` works in.
pub(crate) trait Env {
    /// The path of this program.
    fn exe(&self) -> anyhow::Result<String>;
    /// The Program Files folder, from the system and not from the environment of the user.
    fn program_files(&self) -> anyhow::Result<String>;
    /// Whether the system itself takes `sid` for a SID.
    fn sid_valid(&self, sid: &str) -> bool;
    fn state(&mut self) -> anyhow::Result<Svc>;
    /// Creates the service, or rewrites its settings when it is there.
    fn create(&mut self, exe: &str) -> anyhow::Result<()>;
    fn users(&mut self) -> anyhow::Result<Vec<String>>;
    fn set_users(&mut self, users: &[String]) -> anyhow::Result<()>;
    fn start(&mut self) -> anyhow::Result<()>;
    /// Tells the running service to read its users again, and returns once it has.
    fn reload(&mut self) -> anyhow::Result<()>;
    fn restart(&mut self) -> anyhow::Result<()>;
    /// Waits for the service to be running (up to 15 s).
    fn wait_running(&mut self) -> anyhow::Result<()>;
}

/// Installs the service for the user `sid` and waits for it to run. A program outside Program Files, where the
/// user could swap the file the service manager starts as the system, is refused with exit code 2 and nothing
/// is touched.
pub(crate) fn install(env: &mut impl Env, sid: &str) -> anyhow::Result<()> {
    let exe = env.exe().context("cannot tell where this program is")?;
    let folder = env.program_files().context("cannot find Program Files")?;
    if !under(&exe, &folder) {
        let why = "the tunnel service can only be installed from a program inside Program Files";
        return Err(UsageError(why.to_string()).into());
    }
    if !is_account_sid(sid) {
        let why = "the user must be a user account SID";
        return Err(UsageError(why.to_string()).into());
    }
    if !env.sid_valid(sid) {
        return Err(UsageError("the user is not a valid SID".to_string()).into());
    }
    let svc = env.state()?;
    env.create(&exe)?;
    let users = env.users()?;
    let known = users.iter().any(|u| u.eq_ignore_ascii_case(sid));
    if !known {
        env.set_users(&merge_users(&users, sid))?;
    }
    match next_step(svc, known) {
        Next::Nothing => {}
        Next::Start => env.start()?,
        Next::Reload => {
            if let Err(e) = env.reload() {
                eprintln!("the service did not take the new user list, restarting it: {e:#}");
                env.restart()?;
            }
        }
    }
    env.wait_running()
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
