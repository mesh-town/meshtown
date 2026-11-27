//! macOS: the password window of `osascript … with administrator privileges`, shown at every start.

#![cfg(target_os = "macos")]

use std::io;
use std::path::Path;
use std::process::Command;

use super::command::{osascript_failure, osascript_plan, ElevateError};

pub(crate) fn spawn(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    let plan = osascript_plan(exe, argv);
    let out = Command::new("/usr/bin/osascript")
        .args(&plan.args)
        .output()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => ElevateError::NoAgent,
            _ => ElevateError::Os(e),
        })?;
    match out.status.success() {
        true => Ok(()),
        false => Err(osascript_failure(&String::from_utf8_lossy(&out.stderr))),
    }
}
