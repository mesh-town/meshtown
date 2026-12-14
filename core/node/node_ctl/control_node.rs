//! Page actions on the node: snapshot, adding a member address, applying settings.
//! Bodies of the `NodeControl for NodeCtl` methods; the trait block in `control.rs` only delegates here.

use std::time::Duration;

use tokio::time::Instant;

use crate::config::config_file::Settings;
use crate::node::output::{self, say};
use crate::web_gui::NodeSnapshot;

use super::live_paths::{
    apply_log_capacity, apply_pac_strict, apply_pending_handles, apply_tunnel_apps,
    apply_tunnel_wish, copy_live_paths,
};
use super::peer_addr::parse_peer_line;
use super::snapshot::{self, Collected};
use super::state::{NodeCtl, Phase};

/// The cached snapshot with its age; an empty default when nothing was collected yet.
fn cached_snapshot(cache: Option<&Collected>) -> NodeSnapshot {
    let Some(c) = cache else {
        return NodeSnapshot::default();
    };
    let mut snap = c.snap.clone();
    snap.snapshot_age_ms = c.collected_at.elapsed().as_millis() as u64;
    snap
}

/// The process-wide tunnel switch: it does not wait for a node.
const TUNNEL_PATH: &str = "tunnel.enabled";
const TUNNEL_APPS_PATH: &str = "tunnel.apps";
const TUNNEL_APPS_MODE_PATH: &str = "tunnel.apps_mode";

/// Hands the live paths that belong to the process, not to a node, to their owners.
fn apply_process_wide(live: &[&'static str], effective_settings: &Settings) {
    if live.contains(&"log.ring_lines") {
        apply_log_capacity(effective_settings);
    }
    if live.contains(&"socks.strict") {
        apply_pac_strict(effective_settings, crate::proxy::set_pac_strict);
    }
    // The list first: a request with both fields starts the tunnel with the new list.
    if live.contains(&TUNNEL_APPS_PATH) || live.contains(&TUNNEL_APPS_MODE_PATH) {
        apply_tunnel_apps(effective_settings);
    }
    if live.contains(&TUNNEL_PATH) || list_edit_changes_wish(live, effective_settings) {
        apply_tunnel_wish(effective_settings);
    }
}

/// A list or mode edit alone repeats the wish only when it differs from the controller's:
/// otherwise a failed start would be retried by every edit of the list.
fn list_edit_changes_wish(live: &[&'static str], s: &Settings) -> bool {
    if !(live.contains(&TUNNEL_APPS_PATH) || live.contains(&TUNNEL_APPS_MODE_PATH)) {
        return false;
    }
    #[cfg(feature = "tunnel")]
    if let Some(tunnel) = super::tunnel_handle() {
        return tunnel.desired() != s.process.tunnel_wish();
    }
    let _ = s;
    true
}

impl NodeCtl {
    /// `boot_id` of the slot's current lap.
    pub(super) fn boot_id(&self) -> String {
        let st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        st.boot.id().to_string()
    }

    pub(super) fn snapshot_impl(&self) -> NodeSnapshot {
        let (fixed, mut snap, node, was_stale, boot_id, uptime, start_error, last_id) = {
            let mut st = self
                .ctl_shared
                .ctl_state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let fixed = snapshot::phase_status(&st.phase, st.cache.is_some());
            let snap = cached_snapshot(st.cache.as_ref());
            let node = st.node.clone();
            let stale = st.last_read.elapsed() > Duration::from_secs(5);
            st.last_read = Instant::now();
            (
                fixed,
                snap,
                node,
                stale,
                st.boot.id().to_string(),
                st.boot.uptime_sec(),
                super::restart::start_error_of(&st),
                super::last_id::id_pair_of(&st),
            )
        };
        if was_stale {
            self.ctl_shared.kick.notify_one();
        }
        if let Some(n) = &node {
            snap.node.id = output::short_peer_id(&n.id);
            snap.node.id_full = n.id.to_string();
            snapshot::overlay_members(&mut snap, n);
            snapshot::overlay_exit_interface(&mut snap, n);
        } else if let Some(face) = self.proxy_face() {
            snap.socks = snapshot::socks_of_face(&face.borrow());
        }
        if let (None, Some((short, full))) = (&node, last_id) {
            snap.node.id = short;
            snap.node.id_full = full;
        }
        snap.node.status = fixed.unwrap_or_else(|| snapshot::link_status(&snap));
        self.overlay_web_urls(&mut snap);
        self.overlay_network_sites(&mut snap, node.as_deref());
        snap.boot_id = boot_id;
        snap.node.uptime_sec = uptime;
        snap.node.start_error = start_error;
        snapshot::overlay_process(&mut snap, snapshot::ProcessFacts::collect());
        snap
    }

    /// Fills `web_url` of the shared ports from the mesh addresses the process proxy answers.
    fn overlay_web_urls(&self, snap: &mut NodeSnapshot) {
        let Some(front) = self.proxy_front() else {
            return;
        };
        snapshot::overlay_web_urls(&mut snap.ports.network, &front.mesh_addresses());
    }

    pub(super) fn add_peer_address_impl(&self, line: &str) -> Result<(), String> {
        let node = {
            let st = self
                .ctl_shared
                .ctl_state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match st.phase {
                Phase::Stopping => return Err(super::gates::stopping_text()),
                _ => match &st.node {
                    Some(n) => n.clone(),
                    None => {
                        return Err(format!(
                            "{} has not started yet",
                            crate::node::output::NET_NAME
                        ))
                    }
                },
            }
        };
        let addr = parse_peer_line(line)?;
        if node.id == addr.id {
            return Err("this address belongs to this computer".to_string());
        }
        let line_owned = line.trim().to_string();
        crate::node::output::spawn_on(&self.rt, async move {
            node.introduce(addr).await;
            say("member", format!("member address added: {line_owned}"));
        });
        Ok(())
    }

    pub(super) fn apply_config_impl(&self, settings: &Settings, paths: &[&'static str]) {
        let (live, deferred, node, effective_settings) = {
            let mut st = self
                .ctl_shared
                .ctl_state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            st.live_edits += 1;
            let (live, deferred) = copy_live_paths(&mut st.effective_settings, settings, paths);
            if live.contains(&"ports.used_sites") {
                self.publish_used_sites(&st);
            }
            if st.node.is_none() {
                for p in live
                    .iter()
                    .filter(|p| ![TUNNEL_PATH, TUNNEL_APPS_PATH, TUNNEL_APPS_MODE_PATH].contains(p))
                {
                    if !st.pending.contains(p) {
                        st.pending.push(p);
                    }
                }
            }
            (
                live,
                deferred,
                st.node.clone(),
                st.effective_settings.clone(),
            )
        };
        apply_process_wide(&live, &effective_settings);
        if let Some(n) = &node {
            apply_pending_handles(n, &live, &effective_settings);
        }
        let msg = match (live.is_empty(), deferred.is_empty()) {
            (true, true) => "settings applied: no changes".to_string(),
            (false, true) => format!("settings applied: {}", live.join(", ")),
            (true, false) => format!(
                "settings applied: take effect after a restart: {}",
                deferred.join(", ")
            ),
            (false, false) => format!(
                "settings applied: {}; take effect after a restart: {}",
                live.join(", "),
                deferred.join(", ")
            ),
        };
        say("node", msg);
        self.ctl_shared.kick.notify_one();
    }
}

#[cfg(test)]
#[path = "control_node_status_tests.rs"]
mod status_tests;

#[cfg(test)]
#[path = "control_node_iface_tests.rs"]
mod iface_tests;

#[cfg(test)]
#[path = "tunnel_wish_tests.rs"]
mod tunnel_wish_tests;
