//! macOS: the password window of Authorization Services, shown by the app itself. Where the system has no
//! `AuthorizationExecuteWithPrivileges`, the window of `osascript … with administrator privileges` is the fallback.

#![cfg(target_os = "macos")]

use std::io;
use std::path::Path;
use std::process::Command;

use super::auth_plan::{auth_plan, auth_wait_result};
use super::command::{
    osascript_failure, osascript_install_plan, osascript_plan, osascript_wait_plan, prompt,
    ElevateError,
};
use super::macos_auth;

pub(crate) fn spawn(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    match authorize(exe, argv, prompt(false), false) {
        Some(r) => r.map(drop),
        None => osascript(osascript_plan(exe, argv)),
    }
}

/// Like `spawn`; `update` puts the reason for the replacement of the service in the window.
pub(crate) fn spawn_install(exe: &Path, argv: &[String], update: bool) -> Result<(), ElevateError> {
    match authorize(exe, argv, prompt(update), false) {
        Some(r) => r.map(drop),
        None => osascript(osascript_install_plan(exe, argv, update)),
    }
}

/// Runs the program with administrator rights and waits for it; its failure is the error.
pub(crate) fn run(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    match authorize(exe, argv, prompt(false), true) {
        Some(r) => r.and_then(|out| auth_wait_result(&out)),
        None => osascript(osascript_wait_plan(exe, argv)),
    }
}

fn authorize(
    exe: &Path,
    argv: &[String],
    prompt: &str,
    wait: bool,
) -> Option<Result<String, ElevateError>> {
    let plan = auth_plan(&exe.to_string_lossy(), argv, wait);
    macos_auth::exec(&plan, prompt, wait)
}

fn osascript(plan: super::command::Plan) -> Result<(), ElevateError> {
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
