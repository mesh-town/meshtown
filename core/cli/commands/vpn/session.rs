//! What kind of session runs a command: at the computer, over SSH, or not known. The parts are plain functions of a
//! `/proc` folder and an environment, so a test reads a folder of its own and runs on every system.

// Only Linux checks the session and installs the service with `sudo`; the other builds use the tested parts only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::net::IpAddr;
use std::path::Path;

use super::route::clean_address;

/// The most parents the walk looks at.
const MAX_PARENTS: usize = 64;

/// Variables that a terminal multiplexer sets in its windows.
const MULTIPLEXER_VARS: [&str; 3] = ["TMUX", "STY", "ZELLIJ"];

/// Programs that keep a window alive for a person who comes from another place.
const MULTIPLEXERS: [&str; 5] = ["screen", "SCREEN", "zellij", "dtach", "abduco"];

/// Programs that serve a remote login.
const REMOTE_SERVERS: [&str; 5] = [
    "sshd",
    "sshd-session",
    "sshd-auth",
    "dropbear",
    "mosh-server",
];

/// The kind of session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Session {
    /// At the computer: a console or a window.
    Local,
    /// Over SSH, with the address of the client when it is known.
    Ssh(Option<IpAddr>),
    /// The walk could not tell.
    Unknown,
}

/// One process of the chain: its name and its parent.
struct Proc {
    pid: u32,
    name: String,
    parent: u32,
}

/// The session of the process `pid`. `env` is the own environment of the process.
pub(crate) fn classify(root: &Path, env: &dyn Fn(&str) -> Option<String>, pid: u32) -> Session {
    if MULTIPLEXER_VARS.iter().any(|var| env(var).is_some()) {
        return Session::Unknown;
    }
    let Some(chain) = ancestors(root, pid) else {
        return Session::Unknown;
    };
    if chain.iter().any(|p| is_multiplexer(&p.name)) {
        return Session::Unknown;
    }
    if chain.iter().any(|p| p.name == "mosh-server") {
        // A mosh session keeps its old `SSH_CONNECTION` after the client moves to another network.
        return Session::Ssh(None);
    }
    if let Some(value) = env("SSH_CONNECTION") {
        return Session::Ssh(client_of(&value));
    }
    chain
        .iter()
        .find_map(|p| remote_of(root, p))
        .unwrap_or(Session::Local)
}

/// The parents of `pid`, nearest first, up to (not including) process 1. `None`: a `stat` is not readable, or the
/// chain is too long to end.
fn ancestors(root: &Path, pid: u32) -> Option<Vec<Proc>> {
    let mut next = read_proc(root, pid)?.parent;
    let mut chain = Vec::new();
    while next > 1 {
        if chain.len() >= MAX_PARENTS {
            return None;
        }
        let found = read_proc(root, next)?;
        next = found.parent;
        chain.push(found);
    }
    Some(chain)
}

fn read_proc(root: &Path, pid: u32) -> Option<Proc> {
    let text = std::fs::read_to_string(root.join(pid.to_string()).join("stat")).ok()?;
    let (name, parent) = parse_stat(&text)?;
    Some(Proc { pid, name, parent })
}

/// The name and the parent of a `stat` line `pid (name) S ppid ...`. The name may hold spaces and brackets, so the
/// last closing bracket ends it.
pub(crate) fn parse_stat(text: &str) -> Option<(String, u32)> {
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    let name = text.get(open + 1..close)?;
    let mut rest = text.get(close + 1..)?.split_whitespace();
    rest.next()?;
    let parent = rest.next()?.parse().ok()?;
    Some((name.to_string(), parent))
}

fn is_multiplexer(name: &str) -> bool {
    name.starts_with("tmux") || MULTIPLEXERS.contains(&name)
}

/// Whether this parent shows a remote login: its own environment, when readable, or its name.
fn remote_of(root: &Path, proc: &Proc) -> Option<Session> {
    let environ = std::fs::read(root.join(proc.pid.to_string()).join("environ")).ok();
    let from_env = environ.and_then(|bytes| connection_in(&bytes));
    match (from_env, REMOTE_SERVERS.contains(&proc.name.as_str())) {
        (Some(value), _) => Some(Session::Ssh(client_of(&value))),
        (None, true) => Some(Session::Ssh(None)),
        (None, false) => None,
    }
}

/// The value of `SSH_CONNECTION` in an environment block (entries end with a zero byte).
fn connection_in(bytes: &[u8]) -> Option<String> {
    let entries = bytes.split(|b| *b == 0);
    let found = entries.filter_map(|e| e.strip_prefix(b"SSH_CONNECTION="));
    found
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .next()
}

/// The address of the client: the first word of `client_ip client_port server_ip server_port`.
fn client_of(value: &str) -> Option<IpAddr> {
    clean_address(value.split_whitespace().next()?)
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
