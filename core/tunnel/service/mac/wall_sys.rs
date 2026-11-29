//! The seam over the real `pfctl`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::Context;

use super::Pf;
use crate::tunnel::service::proto::DATA;
use crate::tunnel::state::create_new;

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
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    match token {
        Some(token) => create_new(&path)?.write_all(token.as_bytes()),
        None => Ok(()),
    }
}

pub(super) struct SysPf;

fn pfctl(args: &[&str], stdin: Option<&str>) -> anyhow::Result<String> {
    let mut cmd = Command::new(PFCTL);
    cmd.args(args).stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("run pfctl")?;
    if let (Some(text), Some(mut input)) = (stdin, child.stdin.take()) {
        input
            .write_all(text.as_bytes())
            .context("write the rules to pfctl")?;
    }
    let out = child.wait_with_output().context("wait for pfctl")?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    anyhow::ensure!(
        out.status.success(),
        "pfctl {args:?} failed: {}",
        text.trim()
    );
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

    fn holds(&self, token: &str) -> bool {
        pfctl(&["-s", "References"], None).is_ok_and(|t| holds_in(&t, token))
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
