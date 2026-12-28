//! Handling of the command that ended a node cycle: stop, or switch to another network.

use std::ops::ControlFlow;

use anyhow::Result;

use crate::config::config_file::Settings;
use crate::node::node_ctl::{Cmd, NodeCtl, Relaunch};
use crate::node::output::say;
use crate::transport::net::{NodeSecret, PeerAddr};

use super::super::config::NodeConfig;
use super::super::identity::IdentityState;

/// Why the cycle loop ended: a stop, or the node left its network and takes a new identity.
pub(super) enum CycleEnd {
    Stopped,
    LeftNet {
        secret: NodeSecret,
    },
    /// A cycle after the first could not start; the caller falls back to waiting for a network.
    StartFailed(anyhow::Error),
}

/// A start failed and the process stays up: one log line, then the node waits for a network again with the
/// reason kept for the page.
pub(super) fn fall_back_to_waiting(ctl: &NodeCtl, e: &anyhow::Error) {
    let reason = format!("{e:#}").trim_end_matches('.').to_string();
    say(
        "node",
        format!("start failed: {reason}; the node is still waiting for a town"),
    );
    ctl.fall_back_to_no_network(reason);
}

/// Handles `Switch`: `reload_and_replace`, on success — the new settings into `settings`, a new cfg with the passed
/// `identity` and `initial_peers = peers`, the ring capacity. On error changes nothing.
pub(super) fn apply_switch(
    key: &str,
    peers: Vec<PeerAddr>,
    identity: IdentityState,
    settings: &mut Settings,
    ctl: &NodeCtl,
    relaunch: &Relaunch,
) -> Result<NodeConfig> {
    let (s, mut cfg) = reload_and_replace(key, settings, ctl, relaunch)?;
    *settings = s;
    cfg.identity = identity;
    cfg.initial_peers = peers;
    crate::node::node_ctl::apply_log_capacity(settings);
    Ok(cfg)
}

/// Reads the file and gives its settings to the controller. The page can save the file and apply a change after the
/// read: the text is then old, and it would take a used name away. In that case the file is read again.
fn reload_and_replace(
    key: &str,
    settings: &Settings,
    ctl: &NodeCtl,
    relaunch: &Relaunch,
) -> Result<(Settings, NodeConfig)> {
    let key_changed = settings.net.network_key.as_deref() != Some(key);
    loop {
        let edits = ctl.live_edits();
        let (mut s, mut cfg) = relaunch.reload(key, &previous_with_live_names(settings, ctl))?;
        forget_old_network(&mut s, key_changed);
        // `reload` built `cfg` before the lists of the old network were dropped.
        cfg.settings.log_readers = s.net.log_readers.clone();
        if ctl.replace_unless_edited(&s, edits) {
            return Ok((s, cfg));
        }
    }
}

/// The settings that `reload` keeps when the file cannot be read: the copy from the start of the cycle, with the
/// used names and the log readers of the controller. The page may have changed them since, and the copy does not
/// know it.
fn previous_with_live_names(settings: &Settings, ctl: &NodeCtl) -> Settings {
    let mut previous = settings.clone();
    previous.net.ports_used_sites = ctl.used_sites_now();
    previous.net.log_readers = ctl.log_readers_now();
    previous
}

/// A changed key means another network: its names and its log readers do not carry over, also when the settings
/// come from `prev` (no file, or a file that cannot be read) and nobody cleared them. The same key leaves them alone.
fn forget_old_network(settings: &mut Settings, key_changed: bool) {
    if key_changed {
        settings.net.ports_used_sites.clear();
        settings.net.log_readers = None;
    }
}

/// After the stop: Stop → `Break(Stopped)`; LeaveNet → `Break(LeftNet)`; Switch → `apply_switch` with the old `cfg.identity`, on success `*cfg = new`,
/// on error the line "coming back up with the old key"; then `Break` if a stop was requested meanwhile, else `Continue`.
pub(super) fn after_command(
    cmd: Cmd,
    cfg: &mut NodeConfig,
    settings: &mut Settings,
    ctl: &NodeCtl,
    relaunch: &mut Relaunch,
) -> ControlFlow<CycleEnd> {
    let (key, peers) = match cmd {
        Cmd::Stop => return ControlFlow::Break(CycleEnd::Stopped),
        Cmd::LeaveNet { secret } => return ControlFlow::Break(CycleEnd::LeftNet { secret }),
        Cmd::Switch { key, peers, secret } => {
            if let Some(secret) = secret {
                *relaunch = adopt_identity(ctl, relaunch, secret);
            }
            (key, peers)
        }
    };
    match apply_switch(&key, peers, cfg.identity, settings, ctl, relaunch) {
        Ok(new_cfg) => *cfg = new_cfg,
        Err(e) => say("node", format!("{e:#}; coming back up with the old key")),
    }
    if ctl.stop_requested() {
        return ControlFlow::Break(CycleEnd::Stopped);
    }
    ControlFlow::Continue(())
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "command_devices_tests.rs"]
mod devices_tests;

#[cfg(test)]
#[path = "command_log_tests.rs"]
mod log_tests;

#[cfg(test)]
#[path = "command_sites_tests.rs"]
mod sites_tests;

#[cfg(test)]
#[path = "command_used_tests.rs"]
mod used_tests;

/// The node left its network: the old lists and the remembered node id are dropped, the new identity goes
/// to the control object and the start settings copy; the node returns to waiting for a key.
pub(super) fn forget_network(
    settings: &mut Settings,
    ctl: &NodeCtl,
    relaunch: &Relaunch,
    secret: NodeSecret,
) -> Relaunch {
    settings.net.network_key = None;
    settings.net.route_exits.clear();
    settings.net.route_country = None;
    settings.net.ports_published.clear();
    settings.net.ports_devices.clear();
    settings.net.ports_sites.clear();
    settings.net.ports_used_sites.clear();
    settings.net.log_readers = None;
    ctl.replace_effective_settings(settings);
    ctl.mark_no_network();
    adopt_identity(ctl, relaunch, secret)
}

/// Takes a new node key: the control object and the start copy get it, the remembered node id is dropped.
pub(super) fn adopt_identity(ctl: &NodeCtl, relaunch: &Relaunch, secret: NodeSecret) -> Relaunch {
    ctl.set_owner_secret(secret.clone());
    ctl.forget_node_id();
    Relaunch {
        secret,
        ..relaunch.clone()
    }
}
