//! Live settings paths: which of `Settings` apply to an already running node without a
//! restart, and how. Used by both `state::attach` (deferred paths) and `control::apply_config`
//! (freshly computed ones).

use std::time::Duration;

use crate::config::config_file::fields;
use crate::config::config_file::Settings;
use crate::exit::ExitLimits;
use crate::node::output;
use crate::node::RunningNode;
use crate::proxy::route_country::ExitChoice;

/// Journal ring capacity from the settings (at least one line); shared by the
/// `log.ring_lines` handle, `Switch` and `control_node`.
pub(crate) fn apply_log_capacity(s: &Settings) {
    output::set_log_capacity((s.process.log_ring_lines as usize).max(1));
}

/// Sets the exit stream limit from the settings (`0` means the machine-memory default); open streams stay.
pub(super) fn apply_exit_max_streams(limits: &ExitLimits, s: &Settings) {
    limits.set_max_streams(s.process.exit_max_streams);
}

/// Sets the exit stream window from the settings (`0` means the machine-memory default); open streams keep theirs.
pub(super) fn apply_exit_stream_window(limits: &ExitLimits, s: &Settings) {
    limits.set_stream_window(s.process.exit_stream_window_kib);
}

/// Hands `socks.strict` to `set` (the PAC flag of the proxy front); a parameter keeps tests off the global flag.
/// The tunnel controller takes it too (its next start asks to keep the apps offline); a running tunnel is left be.
pub(super) fn apply_pac_strict(s: &Settings, set: impl FnOnce(bool)) {
    set(s.process.socks_strict);
    apply_tunnel_hold(s);
}

/// Hands `route.exits` and `route.country` to the running node as one choice.
fn apply_route_choice(n: &RunningNode, e: &Settings) {
    n.set_route_choice(ExitChoice {
        exits: e.net.route_exits.clone(),
        country: e.net.route_country,
    });
}

/// Hands `socks.strict` to the tunnel controller: the next start of the helper takes it.
fn apply_tunnel_hold(s: &Settings) {
    #[cfg(feature = "tunnel")]
    if let Some(tunnel) = super::tunnel_handle() {
        tunnel.set_hold(s.process.socks_strict);
    }
    #[cfg(not(feature = "tunnel"))]
    let _ = s;
}

/// Hands `tunnel.enabled` to the tunnel controller (there is none without the feature or before it started).
pub(super) fn apply_tunnel_wish(s: &Settings) {
    #[cfg(feature = "tunnel")]
    if let Some(tunnel) = super::tunnel_handle() {
        tunnel.wish(s.process.tunnel_wish());
    }
    #[cfg(not(feature = "tunnel"))]
    let _ = s;
}

/// Hands `tunnel.apps` (as the mode shapes it) to the tunnel controller: a running tunnel takes the list at once.
pub(super) fn apply_tunnel_apps(s: &Settings) {
    #[cfg(feature = "tunnel")]
    if let Some(tunnel) = super::tunnel_handle() {
        tunnel.set_apps(s.process.helper_apps());
    }
    #[cfg(not(feature = "tunnel"))]
    let _ = s;
}

/// A live-path handle: carries a value from `effective_settings` into the running node.
type Handle = fn(&RunningNode, &Settings);

/// Live-setting handles by path; the set of paths equals `fields::live_paths()` (test `handles_equal_live`).
const HANDLES: [(&str, Handle); 23] = [
    ("exit.enabled", |n, e| {
        n.set_exit_enabled(e.net.exit_enabled)
    }),
    ("exit.interface", |n, e| {
        n.set_exit_interface(e.net.exit_interface.as_deref())
    }),
    ("exit.internal_net", |n, e| {
        n.set_exit_internal_net(&e.net.exit_internal_net)
    }),
    ("checks.enabled", |n, e| {
        n.set_checks_enabled(e.net.checks_enabled)
    }),
    ("checks.interval_sec", |n, e| {
        n.set_check_interval(Duration::from_secs(e.net.check_interval_sec.max(1)))
    }),
    ("probe.interval_sec", |n, e| {
        n.set_probe_interval(Duration::from_secs(e.net.probe_interval_sec.max(1)))
    }),
    ("node.name", |n, e| {
        n.set_node_name(e.net.node_name.as_deref())
    }),
    // Both rows set the whole choice: one edit of the two fields never passes through half a choice.
    ("route.exits", |n, e| apply_route_choice(n, e)),
    ("route.country", |n, e| apply_route_choice(n, e)),
    ("ports.published", |n, e| {
        n.set_ports_published(e.net.ports_published.clone())
    }),
    ("ports.devices", |n, e| {
        n.set_ports_devices(e.net.ports_devices.clone())
    }),
    ("ports.sites", |n, e| {
        n.set_ports_sites(e.net.ports_sites.clone())
    }),
    // The names a guest uses go to the process directory (`NodeCtl::publish_used_sites`), not into the node.
    ("ports.used_sites", |_, _| {}),
    ("ports.opened", |n, e| {
        n.set_ports_opened(e.net.ports_opened.clone())
    }),
    ("log.ring_lines", |_, e| apply_log_capacity(e)),
    ("log.readers", |n, e| {
        n.set_log_readers(e.net.log_readers.clone())
    }),
    // A process-wide handle, not the node's: the stream limit is shared by every network.
    ("exit.max_streams", |_, e| {
        apply_exit_max_streams(&ExitLimits::process(), e)
    }),
    // A process-wide handle, not the node's: the stream window is shared by every network.
    ("exit.stream_window_kib", |_, e| {
        apply_exit_stream_window(&ExitLimits::process(), e)
    }),
    // A process-wide flag, not the node's: the PAC of the one proxy front reads it on every request.
    ("socks.strict", |_, e| {
        apply_pac_strict(e, crate::proxy::set_pac_strict)
    }),
    // The tunnel controller is a process service, not the node's: `apply_config` hands it the wish at once,
    // with or without a node, so there is nothing to push here (and nothing to keep for `attach`).
    ("tunnel.enabled", |_, _| {}),
    // Likewise for `tunnel.apps`: `apply_config` hands the list to the controller.
    ("tunnel.apps", |_, _| {}),
    // And for `tunnel.apps_mode`: it changes what the controller is handed as the list.
    ("tunnel.apps_mode", |_, _| {}),
    // The proxy front reads the setting itself; nothing to push into the node.
    ("proxy.net", |_, _| {}),
];

/// Copies into `effective_settings` only the live ones from `paths`; the rest leave `effective_settings` untouched and go to the second
/// list — "take effect after a restart". Does not take the lock.
pub(super) fn copy_live_paths(
    effective_settings: &mut Settings,
    from: &Settings,
    paths: &[&'static str],
) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut live = Vec::new();
    for &p in paths {
        if let Some(f) = fields::field_by_path(p).filter(|_| is_live(p)) {
            f.value.copy_value_between(from, effective_settings);
            live.push(p);
        }
    }
    (live, deferred_paths(paths))
}

/// Whether the field behind the path exists and takes effect without a restart.
fn is_live(path: &'static str) -> bool {
    fields::field_by_path(path).is_some() && fields::live_paths().contains(&path)
}

/// The paths that take effect only after a restart, in the order given.
fn deferred_paths(paths: &[&'static str]) -> Vec<&'static str> {
    paths.iter().copied().filter(|&p| !is_live(p)).collect()
}

/// Applies live paths to an already running node through the live-setting handles (shared by `attach` — with `pending` —
/// and `apply_config` — with the freshly computed `live`). `log.ring_lines` is a global handle,
/// not tied to the node; `node.name` goes to `set_node_name` (handshakes and the network document).
pub(super) fn apply_pending_handles(
    node: &RunningNode,
    paths: &[&'static str],
    effective_settings: &Settings,
) {
    for &p in paths {
        if let Some((_, handle)) = HANDLES.iter().find(|(path, _)| *path == p) {
            handle(node, effective_settings);
        }
    }
}

#[cfg(test)]
#[path = "live_paths_tests.rs"]
mod tests;
