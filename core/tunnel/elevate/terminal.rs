//! The service for a command in a terminal (`vpn on` on Linux): the same moves as a start through the service, but
//! the install runs `sudo` in the terminal, not a polkit window, and nothing is sent to the service.
//! What `sudo` is asked to run is decided here, on every host; `Host` holds the system calls.

// Only Linux checks the session and installs the service with `sudo`; the other builds use the tested parts only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::command::{word, ElevateError, Plan};
use super::service::{os, Machine, PipeOpen, ServiceState};
use super::service_unix::told_before;

/// The places of `sudo`; `PATH` is not searched, as the user can change it.
pub(crate) const SUDO_PATHS: [&str; 4] = [
    "/usr/bin/sudo",
    "/run/wrappers/bin/sudo",
    "/bin/sudo",
    "/usr/local/bin/sudo",
];

/// The system under the install.
pub(crate) trait Host {
    fn exe(&self) -> io::Result<PathBuf>;
    /// The user that the service is installed for.
    fn uid(&self) -> u32;
    fn is_root(&self) -> bool;
    /// Refuses when the service cannot be installed into its folder.
    fn check_folder(&self) -> anyhow::Result<()>;
    /// Whether the input is a terminal, so `sudo` can ask for a password.
    fn has_terminal(&self) -> bool;
    fn find_sudo(&self) -> Option<PathBuf>;
    /// Writes a line to the error output.
    fn say(&mut self, line: &str);
    /// Runs the program and waits; the exit code, `None` for a signal.
    fn run(&mut self, plan: &Plan) -> io::Result<Option<i32>>;
}

/// A `Machine` that looks at the service as `inner` does, installs it with `sudo`, and sends nothing.
pub(crate) struct Terminal<M, H> {
    inner: M,
    host: H,
}

impl<M, H> Terminal<M, H> {
    pub(crate) fn new(inner: M, host: H) -> Self {
        Self { inner, host }
    }
}

impl<M: Machine, H: Host> Machine for Terminal<M, H> {
    fn look(&mut self) -> (PipeOpen, ServiceState) {
        self.inner.look()
    }

    fn send(&mut self, _line: &str) -> Result<(), ElevateError> {
        Ok(())
    }

    fn install(&mut self) -> Result<(), ElevateError> {
        install_with_sudo(&mut self.host)
    }

    fn elapsed(&self) -> Duration {
        self.inner.elapsed()
    }

    fn pause(&mut self) {
        self.inner.pause();
    }
}

/// The command that installs the service, for a person who is root.
fn root_command(exe: &Path, uid: u32) -> String {
    format!(
        "{} tunnel-service install --user {uid}",
        word(&exe.to_string_lossy())
    )
}

/// The `sudo` plan: `-n` when no terminal can take a password.
fn sudo_plan(sudo: PathBuf, exe: &Path, uid: u32, terminal: bool) -> Plan {
    let own = ["tunnel-service", "install", "--user"].map(String::from);
    let args = (!terminal).then(|| "-n".to_string()).into_iter();
    let args = args.chain([exe.to_string_lossy().into_owned()]).chain(own);
    Plan {
        program: sudo,
        args: args.chain([uid.to_string()]).collect(),
    }
}

/// The line that shows what runs.
fn shown(plan: &Plan) -> String {
    let words = plan.args.iter().map(|a| word(a));
    let own = plan.program.to_string_lossy().into_owned();
    std::iter::once(own)
        .chain(words)
        .collect::<Vec<_>>()
        .join(" ")
}

fn install_with_sudo(host: &mut impl Host) -> Result<(), ElevateError> {
    let exe = host.exe().map_err(ElevateError::Os)?;
    let uid = host.uid();
    if host.is_root() {
        return Err(os("Mesh Town runs as root, so the VPN service cannot be installed for your user. Run Mesh Town and this command as your user, without sudo."));
    }
    // Before `sudo`: the command for root in a later text would be refused the same way.
    told_before(host.check_folder())?;
    let by_root = root_command(&exe, uid);
    let Some(sudo) = host.find_sudo() else {
        return Err(os(&format!("The VPN service is not installed, and sudo is not found. To install it, run this command as root:\n  {by_root}")));
    };
    let plan = sudo_plan(sudo, &exe, uid, host.has_terminal());
    host.say(&format!(
        "To install the VPN service, Mesh Town runs: {}",
        shown(&plan)
    ));
    match host.run(&plan) {
        Ok(Some(0)) => Ok(()),
        Ok(code) => Err(failed(
            &format!("sudo ended with {}", ended(code)),
            &by_root,
        )),
        Err(e) => Err(failed(&format!("sudo did not start: {e}"), &by_root)),
    }
}

fn ended(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("code {code}"),
        None => "a signal".to_string(),
    }
}

fn failed(why: &str, by_root: &str) -> ElevateError {
    os(&format!("The VPN service is not installed: {why}. To install it, run this command as root:\n  {by_root}"))
}

/// The system calls of the install on Linux.
#[cfg(target_os = "linux")]
pub(crate) struct RealHost;

#[cfg(target_os = "linux")]
impl Host for RealHost {
    fn exe(&self) -> io::Result<PathBuf> {
        std::env::current_exe()
    }

    fn uid(&self) -> u32 {
        // SAFETY: `getuid` takes no arguments and cannot fail.
        unsafe { libc::getuid() }
    }

    fn is_root(&self) -> bool {
        // SAFETY: `geteuid` takes no arguments and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

    fn check_folder(&self) -> anyhow::Result<()> {
        crate::tunnel::service::linux::install::check_helper_dir()
    }

    fn has_terminal(&self) -> bool {
        std::io::IsTerminal::is_terminal(&std::io::stdin())
    }

    fn find_sudo(&self) -> Option<PathBuf> {
        super::command::pick_pkexec(&SUDO_PATHS, |p| p.is_file())
    }

    fn say(&mut self, line: &str) {
        eprintln!("{line}");
    }

    fn run(&mut self, plan: &Plan) -> io::Result<Option<i32>> {
        let status = std::process::Command::new(&plan.program)
            .args(&plan.args)
            .status()?;
        Ok(status.code())
    }
}

/// Makes sure the service runs and is of this version, with `sudo` in the terminal when it must be installed.
/// Call it outside the async worker threads: the look at the service blocks on the runtime of `handle`.
#[cfg(target_os = "linux")]
pub(crate) fn ensure_service(handle: &tokio::runtime::Handle) -> Result<(), ElevateError> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _in_runtime = handle.enter();
                let mut machine = Terminal::new(super::service::Sys::new(), RealHost);
                super::service::start_with(&mut machine, "")
            })
            .join()
            .unwrap_or_else(|_| Err(os("the check of the VPN service stopped")))
    })
}

#[cfg(test)]
#[path = "terminal_tests.rs"]
mod tests;
