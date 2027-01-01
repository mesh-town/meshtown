//! Runs a system command with a time limit: the service manager and the firewall tool must not hold the caller
//! for ever.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use anyhow::Context;

/// A command that ended within its limit.
pub(in crate::tunnel) struct Ran {
    pub(in crate::tunnel) done: bool,
    pub(in crate::tunnel) code: Option<i32>,
    pub(in crate::tunnel) stdout: String,
    pub(in crate::tunnel) stderr: String,
}

impl Ran {
    /// Stdout and stderr joined (`pfctl` prints its token on stderr).
    pub(in crate::tunnel) fn text(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

fn name_of(program: &OsStr) -> String {
    Path::new(program)
        .file_name()
        .unwrap_or(program)
        .to_string_lossy()
        .into_owned()
}

/// The error of a program that did not end within its limit.
#[derive(Debug)]
pub(in crate::tunnel) struct TimedOut {
    name: String,
    args: String,
    secs: u64,
}

impl std::fmt::Display for TimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} {} did not answer in {} s",
            self.name, self.args, self.secs
        )
    }
}

impl std::error::Error for TimedOut {}

/// Whether a daemon manager lists the daemon. A manager that is silent does not prove that the daemon is absent.
pub(in crate::tunnel) fn listed(answer: anyhow::Result<bool>) -> bool {
    match answer {
        Ok(listed) => listed,
        Err(e) => e.downcast_ref::<TimedOut>().is_some(),
    }
}

/// Runs `program` with `args`; see [`run_command`].
pub(in crate::tunnel) fn run_timed(
    program: &str,
    args: &[&str],
    stdin: Option<&str>,
    wait: Duration,
) -> anyhow::Result<Ran> {
    let mut command = Command::new(program);
    command.args(args);
    run_command(command, stdin, wait)
}

/// Runs a prepared command. A program that is still running after `wait` is killed and reaped, and that is an
/// error. A failing exit status is not an error here: `done` tells it.
pub(in crate::tunnel) fn run_command(
    mut command: Command,
    stdin: Option<&str>,
    wait: Duration,
) -> anyhow::Result<Ran> {
    let name = name_of(command.get_program());
    let mut child = command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("run {name}"))?;
    let readers = (drain(child.stdout.take()), drain(child.stderr.take()));
    if let (Some(text), Some(mut input)) = (stdin, child.stdin.take()) {
        // A program that ends early closes the pipe: its status tells the rest.
        let _ = input.write_all(text.as_bytes());
    }
    let status = wait_until(&mut child, wait);
    let stdout = readers.0.join().unwrap_or_default();
    let stderr = readers.1.join().unwrap_or_default();
    let Some(status) = status? else {
        let args: Vec<OsString> = command.get_args().map(OsString::from).collect();
        return Err(TimedOut {
            name,
            args: format!("{args:?}"),
            secs: wait.as_secs(),
        }
        .into());
    };
    Ok(Ran {
        done: status.success(),
        code: status.code(),
        stdout,
        stderr,
    })
}

/// Reads a pipe to its end on a thread of its own, so that a full pipe cannot stop the child.
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The status of the child once it ended within `wait`; none after a kill of one still running.
fn wait_until(child: &mut Child, wait: Duration) -> anyhow::Result<Option<ExitStatus>> {
    let end = Instant::now() + wait;
    loop {
        if let Some(status) = child.try_wait().context("wait for the child")? {
            return Ok(Some(status));
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
#[path = "timed_tests.rs"]
mod tests;
