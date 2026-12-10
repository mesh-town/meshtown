//! The service's wire protocol: one request line, one answer line, one request per connection.

use serde::Deserialize;

use crate::tunnel::apps::AppList;

/// The named pipe the service listens on.
pub(crate) const PIPE: &str = r"\\.\pipe\MeshTownTunnel";
/// The name of the service in the service manager.
pub(crate) const SERVICE: &str = "MeshTownTunnel";
/// The version of the protocol the service and the node speak; a service that answers otherwise is old.
/// Raise it when the service changes: an installed service is replaced only then.
pub(crate) const PROTO: u32 = 5;
/// The answer to a connection from a user the service was not installed for.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) const NOT_ALLOWED: &str = "this user may not use the tunnel service";
/// The label of the LaunchDaemon.
#[cfg(target_os = "macos")]
pub(crate) const LABEL: &str = "app.meshtown.tunnel";
/// The service program, a copy of the node's executable.
#[cfg(target_os = "macos")]
pub(crate) const HELPER: &str = "/Library/PrivilegedHelperTools/app.meshtown.tunnel";
/// The property list that starts the service at boot.
#[cfg(target_os = "macos")]
pub(crate) const PLIST: &str = "/Library/LaunchDaemons/app.meshtown.tunnel.plist";
/// The socket the service listens on.
#[cfg(target_os = "macos")]
pub(crate) const SOCKET: &str = "/var/run/meshtown-tunnel.sock";
/// The service's data: the users it serves, the hold, the saved DNS.
#[cfg(target_os = "macos")]
pub(crate) const DATA: &str = "/Library/Application Support/Mesh Town/tunnel";
/// The file in `DATA` with the device name of the hold tunnel while it runs (the node reads it).
#[cfg(target_os = "macos")]
pub(crate) const HOLD_TUN_FILE: &str = "hold-tun";
/// The service program on Linux, a copy of the node's executable.
#[cfg(target_os = "linux")]
pub(crate) const HELPER: &str = "/usr/local/libexec/meshtown-tunnel";
/// The name of the unit in systemd.
#[cfg(target_os = "linux")]
pub(crate) const UNIT_NAME: &str = "meshtown-tunnel.service";
/// The unit file that starts the service at boot.
#[cfg(target_os = "linux")]
pub(crate) const UNIT: &str = "/etc/systemd/system/meshtown-tunnel.service";
/// The socket the service listens on.
#[cfg(target_os = "linux")]
pub(crate) const SOCKET: &str = "/run/meshtown-tunnel.sock";
/// The service's data: the users it serves, the hold, the saved DNS.
#[cfg(target_os = "linux")]
pub(crate) const DATA: &str = "/var/lib/meshtown-tunnel";
/// The file in `DATA` with the device name of the hold tunnel while it runs (the node reads it).
#[cfg(target_os = "linux")]
pub(crate) const HOLD_TUN_FILE: &str = "hold-tun";
/// A request line longer than this is not ours.
pub(crate) const MAX_REQUEST: usize = 65536;
/// The answer to a `start` while another tunnel is on.
pub(crate) const BUSY: &str = "another tunnel is already on";
/// The answer to a `start` once the service has begun to stop.
pub(crate) const CLOSING: &str = "the tunnel service is stopping";
/// The answer to `stop` and `reload` from a program that did not start the tunnel.
pub(crate) const NOT_OWNER: &str = "the tunnel was started by another program";

/// A request of the channel.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Status,
    Stop,
    Reload,
    Release,
    Start {
        socks: u16,
        apps: AppList,
        hold: bool,
    },
    /// The list and the strictness changed: the saved protection follows. A tunnel that runs takes the list.
    Hold {
        apps: AppList,
        hold: bool,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartBody {
    socks: u16,
    #[serde(default)]
    apps: Vec<String>,
    #[serde(default)]
    hold: bool,
}

/// The request in `line` (its line end is ignored); the error is the text for the client.
pub(crate) fn parse(line: &str) -> Result<Request, String> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    match (word, rest) {
        ("status", "") => Ok(Request::Status),
        ("stop", "") => Ok(Request::Stop),
        ("reload", "") => Ok(Request::Reload),
        ("release", "") => Ok(Request::Release),
        ("start", body) if !body.is_empty() => start(body),
        ("hold", body) if !body.is_empty() => hold(body),
        _ => Err("unknown command".to_string()),
    }
}

fn start(body: &str) -> Result<Request, String> {
    let body: StartBody = serde_json::from_str(body).map_err(|_| "bad start request")?;
    let clean = body.apps.iter().all(|a| !a.contains(['\r', '\n']));
    if body.socks == 0 || !clean {
        return Err("bad start request".to_string());
    }
    let apps = AppList::parse(&body.apps.join("\n"));
    Ok(Request::Start {
        socks: body.socks,
        apps,
        hold: body.hold,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoldBody {
    #[serde(default)]
    apps: Vec<String>,
    #[serde(default)]
    hold: bool,
}

fn hold(body: &str) -> Result<Request, String> {
    let body: HoldBody = serde_json::from_str(body).map_err(|_| "bad hold request")?;
    if body.apps.iter().any(|a| a.contains(['\r', '\n'])) {
        return Err("bad hold request".to_string());
    }
    let apps = AppList::parse(&body.apps.join("\n"));
    Ok(Request::Hold {
        apps,
        hold: body.hold,
    })
}

/// The answer line with the state of the tunnel.
pub(crate) fn state_line(state: &str, iface: &str, reason: &str) -> String {
    serde_json::json!({ "state": state, "iface": iface, "reason": reason, "proto": PROTO, "version": env!("CARGO_PKG_VERSION") })
        .to_string()
}

/// The answer line with an error.
pub(crate) fn error_line(why: &str) -> String {
    serde_json::json!({ "error": why }).to_string()
}

#[cfg(test)]
#[path = "proto_tests.rs"]
mod tests;
