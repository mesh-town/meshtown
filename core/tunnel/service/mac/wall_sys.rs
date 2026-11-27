//! The seam over the real `pfctl`.

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::Context;

use super::Pf;

const PFCTL: &str = "/sbin/pfctl";
const ANCHOR: &str = "com.apple/meshtown";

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
}
