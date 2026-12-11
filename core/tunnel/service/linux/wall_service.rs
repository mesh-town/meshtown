//! The rule of the wall that lets the service out. The best rule is the cgroup of the service: only its own
//! sockets pass. When the process does not run as the service unit, the rule is "every root process" instead.
//! The choice is made once per process. The parsing is a plain function, so tests run on any system.

use std::sync::Mutex;

#[cfg(target_os = "linux")]
use crate::tunnel::service::proto::UNIT_NAME;

/// The name of the unit; the same text as in `proto` (there it exists on Linux only, and tests run on any system).
#[cfg(not(target_os = "linux"))]
const UNIT_NAME: &str = "meshtown-tunnel.service";

/// The rule that lets out every process of the user root (the fallback).
pub(super) const ROOT_RULE: &str = "meta skuid 0 accept";

/// The rule for the cgroup of the service unit, from the text of `/proc/self/cgroup` (cgroup v2 line `0::<path>`).
/// None when there is no such line, or when the path is not the one of the unit (a manual start would let out
/// the cgroup of a whole session).
pub(super) fn service_rule(proc_cgroup: &str) -> Option<String> {
    let path = proc_cgroup.lines().find_map(|l| l.strip_prefix("0::"))?;
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.last() != Some(&UNIT_NAME) {
        return None;
    }
    Some(format!(
        "socket cgroupv2 level {} \"{}\" accept",
        parts.len(),
        parts.join("/")
    ))
}

/// The rule of this process: the stored choice, made at the first call.
pub(super) fn current(chosen: &Mutex<Option<String>>) -> String {
    let mut slot = chosen.lock().unwrap_or_else(|e| e.into_inner());
    slot.get_or_insert_with(initial).clone()
}

/// Sets the rule of this process.
pub(super) fn set(chosen: &Mutex<Option<String>>, rule: &str) {
    let mut slot = chosen.lock().unwrap_or_else(|e| e.into_inner());
    *slot = Some(rule.to_string());
}

#[cfg(target_os = "linux")]
fn initial() -> String {
    let text = std::fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
    service_rule(&text).unwrap_or_else(|| {
        tracing::warn!(
            "the service has no cgroup of its own, so the protection does not block programs that run as root"
        );
        ROOT_RULE.to_string()
    })
}

#[cfg(not(target_os = "linux"))]
fn initial() -> String {
    ROOT_RULE.to_string()
}

#[cfg(test)]
#[path = "wall_service_tests.rs"]
mod tests;
