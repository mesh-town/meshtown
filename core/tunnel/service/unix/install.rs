//! Installing and removing the service on macOS and Linux, as decisions over an environment: in which order the
//! files are written and the service is loaded, and when the running one is left alone. The files and the service
//! manager are in the module of the system; here is only what a test can run with a stand-in.

use anyhow::Context;

use crate::cli::exit::UsageError;
use crate::tunnel::service::proto::{DATA, HELPER, SOCKET};

/// The world `install` and `uninstall` work in.
pub(crate) trait Env {
    fn is_root(&self) -> bool;
    /// The path of this program.
    fn exe(&self) -> anyhow::Result<String>;
    /// Runs this program again as root with `argv`, behind the password window.
    fn ask_admin(&mut self, argv: &[String]) -> anyhow::Result<()>;
    /// Refuses when others can change the folder of the service program, or a folder above it.
    fn check_helper_dir(&mut self) -> anyhow::Result<()>;
    fn make_data_dir(&mut self) -> anyhow::Result<()>;
    fn users(&mut self) -> anyhow::Result<Vec<String>>;
    fn set_users(&mut self, users: &[String]) -> anyhow::Result<()>;
    /// Whether the installed service program is the same file as `exe`.
    fn helper_is(&mut self, exe: &str) -> anyhow::Result<bool>;
    /// Puts a copy of `exe` in place of the service program: root's, 0755, swapped in by a rename.
    fn copy_helper(&mut self, exe: &str) -> anyhow::Result<()>;
    /// Writes the file of the service the same way: root's, 0644.
    fn write_unit(&mut self, text: &str) -> anyhow::Result<()>;
    fn loaded(&mut self) -> anyhow::Result<bool>;
    /// Whether the service is on this machine: its file is there, or the service manager knows it.
    fn installed(&mut self, unit_file: &str) -> anyhow::Result<bool> {
        Ok(std::path::Path::new(unit_file).exists() || self.loaded()?)
    }
    /// Unloads the service; one that is not loaded is not an error.
    fn unload(&mut self) -> anyhow::Result<()>;
    fn load(&mut self) -> anyhow::Result<()>;
    /// Waits for the service's socket (up to 15 s).
    fn wait_socket(&mut self) -> anyhow::Result<()>;
    fn wall_open(&mut self) -> anyhow::Result<()>;
    /// Puts the saved DNS back (or heals the keys of the store when nothing was saved).
    fn put_dns_back(&mut self) -> anyhow::Result<()>;
    /// Removes a file or a folder; one that is not there is not an error.
    /// Removes a folder only when it is empty; one that is not there or not empty is left.
    fn remove_empty_dir(&mut self, path: &str) -> anyhow::Result<()>;
    fn remove(&mut self, path: &str) -> anyhow::Result<()>;
}

/// The folders that must be root's with mode 0755 (outermost first): the service trusts what it reads from
/// them, so nobody else may write there. They run from below `top` down to `data`.
pub(crate) fn secured_dirs(data: &str, top: &str) -> Vec<String> {
    let stop = std::path::Path::new(top);
    let mut dirs: Vec<String> = std::path::Path::new(data)
        .ancestors()
        .take_while(|p| *p != stop)
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    dirs.reverse();
    dirs
}

/// The users in the file just read: no file is no users, any other failure is an error, because the list is
/// written back and a failed read taken for an empty list would drop the users that were let in.
pub(crate) fn parse_users(read: std::io::Result<String>) -> anyhow::Result<Vec<String>> {
    match read {
        Ok(text) => Ok(text.lines().map(str::to_string).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).context("cannot read the list of users"),
    }
}

fn usage(text: &str) -> anyhow::Error {
    UsageError(text.to_string()).into()
}

/// The user id in `text`; zero (root needs no entry) and anything not a number are refused.
fn parse_uid(text: &str) -> anyhow::Result<u32> {
    match text.parse::<u32>() {
        Ok(uid) if uid > 0 => Ok(uid),
        _ => Err(usage("the user must be a numeric user id above zero")),
    }
}

/// Installs the service for the user `user` (a user id) and waits for its socket; `unit` makes the text of the file
/// of the service from the path of the service program. The running service is left
/// alone when the program is the same and the user is already let in; a new user only joins the list, which the
/// service reads at every connection.
pub(crate) fn install_with(
    env: &mut impl Env,
    user: &str,
    unit: impl Fn(&str) -> String,
) -> anyhow::Result<()> {
    let uid = parse_uid(user)?.to_string();
    env.check_helper_dir()?;
    let exe = env.exe()?;
    let loaded = env.loaded()?;
    let same = env.helper_is(&exe)?;
    env.make_data_dir()?;
    let users = env.users()?;
    if !users.contains(&uid) {
        let all = [users, vec![uid]].concat();
        env.set_users(&all)?;
    }
    if !same {
        env.copy_helper(&exe)?;
    }
    env.write_unit(&unit(HELPER))?;
    match same && loaded {
        true => Ok(()),
        false => restart(env),
    }
}

/// Unloads and loads the service again. When the new service does not come up, the wall of the held tunnel is
/// opened: a wall without a service can be removed neither from the node nor from the page.
fn restart(env: &mut impl Env) -> anyhow::Result<()> {
    env.unload()?;
    let started = env.load().and_then(|()| env.wait_socket());
    if started.is_err() {
        open_wall_after_failure(env);
    }
    started
}

fn open_wall_after_failure(env: &mut impl Env) {
    if let Err(e) = env.wall_open() {
        tracing::warn!("cannot open the wall after a failed restart: {e:#}");
    }
}

/// Takes the service away: `unit_file` is the file of the service, `top` the folder above the data folders (see
/// `secured_dirs`). Without root it asks for the password and runs itself again, unless there is no service.
pub(crate) fn uninstall_with(env: &mut impl Env, unit_file: &str, top: &str) -> anyhow::Result<()> {
    if !env.is_root() {
        return ask_uninstall(env, unit_file);
    }
    env.unload()?;
    env.wall_open()?;
    if let Err(e) = env.put_dns_back() {
        tracing::warn!("cannot put the DNS back: {e:#}");
    }
    for path in [unit_file, HELPER, DATA] {
        env.remove(path)?;
    }
    env.remove_empty_dir(&secured_dirs(DATA, top)[0])?;
    env.remove(SOCKET)
}

fn ask_uninstall(env: &mut impl Env, unit_file: &str) -> anyhow::Result<()> {
    if !env.installed(unit_file)? {
        println!("The tunnel service is not installed. Nothing to remove.");
        return Ok(());
    }
    env.ask_admin(&["tunnel-service".to_string(), "uninstall".to_string()])
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
