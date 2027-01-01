//! Page actions: `impl web_gui::NodeControl for NodeCtl` — snapshot, domain search/check,
//! adding a member address, applying settings, joining/leaving a network, invite. State
//! and gates (`running_node_for_action`, `known_domains`) live in `gates.rs`/`state.rs`; live paths in `live_paths.rs`.

use tokio::sync::mpsc::UnboundedSender;

use crate::config::config_file::Settings;
use crate::invite::InviteHead;
use crate::node::output::{self, say};
use crate::web_gui::{
    ActionError, InviteJoinView, InviteTextFuture, InvitesFuture, LogPage, MemberActionReq,
    MemberFuture, MemberLogFuture, NetRoles, NodeControl, NodeSnapshot, OwnName, PendingInvite,
    SaveKey,
};

use super::invite_wait;
use super::state::{Cmd, NodeCtl, NodeCtlShared, Phase};

impl NodeControl for NodeCtl {
    fn own_name(&self) -> Option<OwnName> {
        self.own_name_impl()
    }

    fn snapshot(&self) -> NodeSnapshot {
        self.snapshot_impl()
    }

    fn log_after(&self, after: u64, limit: usize, net: Option<&str>) -> LogPage {
        output::log_page_for(&self.boot_id(), after, limit.max(1), net)
    }

    fn find_exit(&self, domain: &str) -> Result<(), ActionError> {
        self.find_exit_impl(domain)
    }

    fn check_domain(&self, domain: &str) -> Result<(), ActionError> {
        self.check_domain_impl(domain)
    }

    fn check_all(&self) -> Result<u64, ActionError> {
        self.check_all_impl()
    }

    fn add_domain(&self, domain: &str) -> Result<String, ActionError> {
        self.add_domain_impl(domain)
    }

    fn remove_domain(&self, domain: &str) -> Result<String, ActionError> {
        self.remove_domain_impl(domain)
    }

    fn add_peer_address(&self, line: &str) -> Result<(), String> {
        self.add_peer_address_impl(line)
    }

    fn apply_config(&self, settings: &Settings, paths: &[&'static str]) {
        self.apply_config_impl(settings, paths)
    }

    fn switch_network(&self, key: &str) {
        self.join_with_peers(key, Vec::new());
    }

    fn stop(&self) {
        self.request_stop();
        say("node", "stopping at the page's request");
    }

    fn restart(&self) -> Result<(), ActionError> {
        self.request_restart()?;
        say("node", "restarting the node at the page's request");
        Ok(())
    }

    /// Joining or switching a network: cancels the invite wait and sends the command (`begin_network_switch`).
    fn join_with_peers(&self, key: &str, peers: Vec<crate::transport::net::PeerAddr>) {
        {
            let mut st = self
                .ctl_shared
                .ctl_state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            invite_wait::cancel(&mut st);
        }
        begin_network_switch(&self.ctl_shared, &self.cmd_tx, key, peers, None);
    }

    fn join_by_invite(
        &self,
        head: InviteHead,
        peers: Vec<crate::transport::net::PeerAddr>,
        save: SaveKey,
    ) -> Result<(), ActionError> {
        invite_wait::start(self, head, peers, save)
    }

    fn applied_proxy(&self) -> Option<crate::proxy::ProxyFace> {
        self.proxy_face().map(|face| face.borrow().clone())
    }

    fn members(&self) -> MemberFuture {
        self.members_impl()
    }

    fn member_log(&self, id: String) -> MemberLogFuture {
        self.member_log_impl(id)
    }

    fn member_action(&self, act: MemberActionReq) -> MemberFuture {
        self.member_action_impl(act)
    }

    fn open_invites(&self) -> InvitesFuture {
        self.open_invites_impl()
    }

    fn relabel_invite(&self, hash: String, for_whom: Option<String>) -> InvitesFuture {
        self.relabel_invite_impl(hash, for_whom)
    }

    fn revoke_invite(&self, hash: String) -> InvitesFuture {
        self.revoke_invite_impl(hash)
    }

    fn invite_text(&self, hash: String) -> InviteTextFuture {
        self.invite_text_impl(hash)
    }

    fn net_roles(&self) -> Option<NetRoles> {
        self.net_roles_impl()
    }

    fn invite_join(&self) -> Option<InviteJoinView> {
        let st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        invite_wait::view(&st)
    }

    /// Invite of a live node: building the string and recording the issue — in `invite_wait::make_invite`.
    fn invite_pending(&self, for_whom: Option<&str>) -> Result<PendingInvite, ActionError> {
        invite_wait::make_invite(self, for_whom)
    }
}

/// Body of joining a network. From `Stopping` — a refusal, no command is sent. From `NoNetwork`, `Starting`, `Up` —
/// phase `Starting` (see [`mark_starting`]), command to the channel; the journal line depends on the previous phase
/// (first join or restart) and on whether addresses came with the invite. Does not touch the invite wait:
/// its task calls this function itself.
pub(super) fn begin_network_switch(
    ctl_shared: &NodeCtlShared,
    cmd_tx: &UnboundedSender<Cmd>,
    key: &str,
    peers: Vec<crate::transport::net::PeerAddr>,
    secret: Option<crate::transport::net::NodeSecret>,
) {
    let Some(from_no_network) = mark_starting(ctl_shared) else {
        say(
            "node",
            format!(
                "stop already in progress, network switch {} skipped",
                crate::node::output::NET_NAME
            ),
        );
        return;
    };
    let peers_count = peers.len();
    let _ = cmd_tx.send(Cmd::Switch {
        key: key.to_string(),
        peers,
        secret,
    });
    say("node", switch_line(from_no_network, peers_count));
}

/// Moves the phase to `Starting` under the lock; `None` while stopping, otherwise whether it came from `NoNetwork`.
fn mark_starting(ctl_shared: &NodeCtlShared) -> Option<bool> {
    let mut st = ctl_shared
        .ctl_state
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if matches!(st.phase, Phase::Stopping) {
        return None;
    }
    let from_no_network = matches!(st.phase, Phase::NoNetwork);
    st.phase = Phase::Starting;
    Some(from_no_network)
}

/// The journal line for a network switch: first join or restart, plus the number of addresses from the invite.
fn switch_line(from_no_network: bool, peers_count: usize) -> String {
    let mut msg = if from_no_network {
        format!(
            "joining the {} network: starting the node",
            crate::node::output::NET_NAME
        )
    } else {
        format!(
            "switching the {} network: restarting the node",
            crate::node::output::NET_NAME
        )
    };
    if peers_count > 0 {
        msg.push_str(&format!(" (addresses from the invite: {peers_count})"));
    }
    msg
}
