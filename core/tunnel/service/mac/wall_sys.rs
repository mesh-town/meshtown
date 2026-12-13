//! The seam over the real `pfctl`.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::Context;

use super::Pf;
use crate::tunnel::service::proto::DATA;
use crate::tunnel::service::unix::timed::run_timed;
use crate::tunnel::state::{create_new, remove_if_there, PUBLIC};

const PFCTL: &str = "/sbin/pfctl";
const ANCHOR: &str = "com.apple/meshtown";
/// The file of the data directory that keeps the `pf` token across a death of the service.
const TOKEN_FILE: &str = "pf-token";

/// The token in the file of `dir`; none if there is no file or it holds anything but digits.
pub(super) fn read_token_in(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(TOKEN_FILE)).ok()?;
    let token = text.trim();
    (!token.is_empty() && token.chars().all(|c| c.is_ascii_digit())).then(|| token.to_string())
}

/// Writes the token into the file of `dir` (a new file, a link is not followed); none removes the file.
pub(super) fn write_token_in(dir: &Path, token: Option<&str>) -> std::io::Result<()> {
    let path = dir.join(TOKEN_FILE);
    remove_if_there(&path)?;
    match token {
        Some(token) => create_new(&path, PUBLIC)?.write_all(token.as_bytes()),
        None => Ok(()),
    }
}

pub(super) struct SysPf;

/// How long `pfctl` may take to answer; a later one is killed, so that the lock of the token is not held for ever.
const PFCTL_WAIT: Duration = Duration::from_secs(10);

fn pfctl(args: &[&str], stdin: Option<&str>) -> anyhow::Result<String> {
    let text = run_within(PFCTL, args, stdin, PFCTL_WAIT)?;
    Ok(text)
}

/// Runs `program`; its stdout and stderr joined (`pfctl` prints the token on stderr). A program that is still
/// running after `wait` is killed and reaped, and that is an error; so is a failing exit status.
pub(super) fn run_within(
    program: &str,
    args: &[&str],
    stdin: Option<&str>,
    wait: Duration,
) -> anyhow::Result<String> {
    let ran = run_timed(program, args, stdin, wait)?;
    let name = Path::new(program)
        .file_name()
        .map_or_else(|| program.to_string(), |n| n.to_string_lossy().into_owned());
    let text = ran.text();
    anyhow::ensure!(ran.done, "{name} {args:?} failed: {}", text.trim());
    Ok(text)
}

/// The token in the output of `pfctl -E` ("Token : 123456").
pub(super) fn parse_token(text: &str) -> Option<String> {
    let rest = text.split("Token :").nth(1)?;
    let token: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!token.is_empty()).then_some(token)
}

/// Whether the output of `pfctl -s References` lists `token`: it must equal a whole field of a line
/// (`PID  Process Name  TOKEN  TIMESTAMP`), not a part of one.
pub(super) fn holds_in(output: &str, token: &str) -> bool {
    !token.is_empty()
        && output
            .lines()
            .any(|l| l.split_whitespace().any(|field| field == token))
}

impl Pf for SysPf {
    /// Without the notes `pfctl` prints on every call ("No ALTQ support in kernel").
    fn main_rules(&self) -> anyhow::Result<String> {
        let text = pfctl(&["-s", "rules"], None)?;
        Ok(text
            .lines()
            .filter(|l| !l.contains("ALTQ"))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    fn load_main(&self) -> anyhow::Result<()> {
        pfctl(&["-f", "/etc/pf.conf"], None).map(drop)
    }

    fn load(&self, rules: &str) -> anyhow::Result<()> {
        pfctl(&["-a", ANCHOR, "-f", "-"], Some(rules)).map(drop)
    }

    fn enable(&self) -> anyhow::Result<String> {
        let text = pfctl(&["-E"], None)?;
        parse_token(&text).context("pfctl gave no token")
    }

    fn flush(&self) -> anyhow::Result<()> {
        pfctl(&["-a", ANCHOR, "-F", "rules"], None).map(drop)
    }

    fn release(&self, token: &str) -> anyhow::Result<()> {
        pfctl(&["-X", token], None).map(drop)
    }

    fn holds(&self, token: &str) -> anyhow::Result<bool> {
        let text = pfctl(&["-s", "References"], None)?;
        Ok(holds_in(&text, token))
    }

    fn interfaces(&self) -> anyhow::Result<Vec<String>> {
        interface_names().context("list the network interfaces")
    }

    fn resolvers(&self) -> anyhow::Result<Vec<std::net::IpAddr>> {
        super::dns::system_resolvers()
    }

    fn saved_token(&self) -> Option<String> {
        read_token_in(Path::new(DATA))
    }

    fn save_token(&self, token: Option<&str>) -> anyhow::Result<()> {
        write_token_in(Path::new(DATA), token).context("keep the pf token")
    }
}

/// The names of the interfaces the system has now (`if_nameindex`); an error when the call fails.
pub(super) fn interface_names() -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    // SAFETY: `if_nameindex` returns an array ended by an entry with index 0 and name null; it is read only up
    // to that entry and handed back to `if_freenameindex` once.
    unsafe {
        let list = libc::if_nameindex();
        if list.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let mut entry = list;
        while (*entry).if_index != 0 && !(*entry).if_name.is_null() {
            let name = std::ffi::CStr::from_ptr((*entry).if_name);
            names.push(name.to_string_lossy().into_owned());
            entry = entry.add(1);
        }
        libc::if_freenameindex(list);
    }
    Ok(names)
}

#[cfg(test)]
#[path = "wall_sys_tests.rs"]
mod tests;
