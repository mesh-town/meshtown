//! Joining by invite on a node: waiting for members in a background task, and the state for the page.
//!
//! What it does: `start` checks the string's expiry, cancels the previous wait and starts `redeem`;
//! on receiving the key, saves it (`SaveKey`) and sends the node a join-network command; a final refusal
//! leaves the `Refused` view in the state until a new join, network creation or a stop clears it.
//! What it does not do: does not change the node phase during the wait and does not parse the invite string.
//! Links: `control.rs` (`NodeControl` methods), `state.rs` (fields `invite_wait`, `invite_gen`).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc::UnboundedSender;
use tokio::task::AbortHandle;

use super::control::begin_network_switch;
use super::invite_follow::{following, POLL};
use super::state::{Cmd, NodeCtl, NodeCtlShared, NodeCtlState, Phase};
use crate::invite::redeem::{redeem, RedeemError, RedeemOpts};
use crate::invite::rekey::redeem_or_rekey;
use crate::invite::{check_fresh, InviteHead, NotAdmin, OutOfNetwork, INVITE_TTL_SECS};
use crate::members::network_key::NetworkKey;
use crate::node::output::say;
use crate::transport::net::{NodeSecret, PeerAddr};
use crate::web_gui::{ActionError, InviteJoinState, InviteJoinView, PendingInvite, SaveKey};

const TEXT_WAITING: &str =
    "Waiting for network members: as soon as anyone from the invite is online, \
this computer will join the network.";

/// Slot in `NodeCtlState`: the generation the page sees, and the task handle (`Refused` no longer has one).
pub(super) struct InviteWait {
    invite_gen: u64,
    view: InviteJoinView,
    task: Option<AbortHandle>,
}

/// Invite of a live node. Under the lock — only choosing and cloning the node; the string is built without
/// the lock, recording the issue in the network document — in the returned `PendingInvite`.
pub(super) fn make_invite(
    ctl: &NodeCtl,
    for_whom: Option<&str>,
) -> Result<PendingInvite, ActionError> {
    let node = {
        let st = ctl
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        match (&st.phase, &st.node) {
            (Phase::Up, Some(n)) => n.clone(),
            (Phase::NoNetwork, _) => {
                return Err(ActionError::Busy(format!(
                    "this computer has not joined the {} network yet",
                    crate::node::output::NET_NAME
                )))
            }
            (Phase::Stopping, _) => return Err(super::gates::busy_stopping()),
            _ => return Err(super::gates::busy_starting()),
        }
    };
    if node.stack.is_closed() {
        return Err(super::gates::busy_stopping());
    }
    let issued = crate::invite::make(&node.invite_source(), for_whom).map_err(make_error)?;
    Ok(PendingInvite::pending(
        super::control_invites_text::commit_and_keep(issued, node.kept_invites_path.clone()),
    ))
}

/// The page-facing error of a failed `invite::make`: the admin-only and the left-the-network
/// refusals have their own codes.
fn make_error(e: anyhow::Error) -> ActionError {
    if let Some(denied) = e.downcast_ref::<NotAdmin>() {
        return denied_with("not_admin", denied);
    }
    if let Some(out) = e.downcast_ref::<OutOfNetwork>() {
        return denied_with("not_in_network", out);
    }
    ActionError::Internal(format!("invite could not be built: {e:#}"))
}

fn denied_with(code: &'static str, refusal: &dyn std::fmt::Display) -> ActionError {
    ActionError::Denied {
        code,
        message: refusal.to_string(),
    }
}

/// Starts the wait. A previous wait or refusal is cleared; the node phase does not change.
pub(super) fn start(
    ctl: &NodeCtl,
    head: InviteHead,
    peers: Vec<PeerAddr>,
    save: SaveKey,
) -> Result<(), ActionError> {
    let mut st = ctl
        .ctl_shared
        .ctl_state
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if matches!(st.phase, Phase::Stopping) {
        return Err(super::gates::busy_stopping());
    }
    check_fresh(&head, now_unix()).map_err(|e| ActionError::Invalid(e.to_string()))?;
    cancel(&mut st);
    st.invite_gen += 1;
    let invite_gen = st.invite_gen;
    let view = waiting_view(&head);
    let test_net = st.test_net.clone();
    let owner = st.owner.clone();
    let job = Job {
        ctl_shared: ctl.ctl_shared.clone(),
        cmd_tx: ctl.cmd_tx.clone(),
        invite_gen,
        head,
        peers,
        save,
        test_net,
        owner,
    };
    let task = crate::node::output::spawn_on(&ctl.rt, job.run());
    st.invite_wait = Some(InviteWait {
        invite_gen,
        view,
        task: Some(task.abort_handle()),
    });
    drop(st);
    say("node", "joining by invite: waiting for network members");
    Ok(())
}

/// Clears the wait or refusal: the task is aborted, the slot is emptied.
pub(super) fn cancel(st: &mut NodeCtlState) {
    let Some(wait) = st.invite_wait.take() else {
        return;
    };
    if let Some(task) = wait.task {
        task.abort();
    }
}

/// What to show the page.
pub(super) fn view(st: &NodeCtlState) -> Option<InviteJoinView> {
    st.invite_wait.as_ref().map(|w| w.view.clone())
}

fn waiting_view(head: &InviteHead) -> InviteJoinView {
    InviteJoinView {
        state: InviteJoinState::Waiting,
        message: TEXT_WAITING.to_string(),
        label: head.label.clone(),
        expires_unix: head.made_unix.saturating_add(INVITE_TTL_SECS),
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Everything the wait task needs; `run` lives in the node runtime.
struct Job {
    ctl_shared: Arc<NodeCtlShared>,
    cmd_tx: UnboundedSender<Cmd>,
    invite_gen: u64,
    head: InviteHead,
    peers: Vec<PeerAddr>,
    save: SaveKey,
    test_net: Option<Arc<crate::transport::net::mem::MemNet>>,
    owner: Option<NodeSecret>,
}

impl Job {
    async fn run(self) {
        let Some(owner) = self.owner.clone() else {
            return self.refuse(RedeemError::Bind(
                "this computer's own key is not known".to_string(),
            ));
        };
        let fresh = || {
            crate::config::config_file::new_secret()
                .map_err(|e| RedeemError::Bind(format!("{e:#}")))
        };
        let (head, peers, net) = (&self.head, &self.peers, self.test_net.as_ref());
        let result =
            redeem_or_rekey(&owner, fresh, |secret| attempt(head, peers, net, secret)).await;
        match result {
            Ok(done) => {
                let text = self.head.key_text(&done.key);
                self.accept(text, done.new_owner)
            }
            Err(why) => self.refuse(why),
        }
    }

    /// Key received: clearing the slot if the generation matches (a cancelled wait writes
    /// nothing), writing to the file (if that fails — a journal line, the node still joins), joining the network
    /// with the addresses from the string. A new node key (the old one was refused as excluded) is stored with
    /// the network key and handed to the node in the same command.
    fn accept(self, key_text: String, new_owner: Option<NodeSecret>) {
        if !release(&self.ctl_shared, self.invite_gen) {
            return;
        }
        if new_owner.is_some() {
            say(
                "node",
                "the network refused this computer's key as excluded; joined with a new key",
            );
        }
        if let Err(e) = (self.save)(&key_text, new_owner.as_ref()) {
            say(
                "node",
                format!("network key was not saved to the settings file: {e}"),
            );
        }
        begin_network_switch(
            &self.ctl_shared,
            &self.cmd_tx,
            &key_text,
            self.peers,
            new_owner,
        );
    }

    /// Final refusal: if the generation matches, the slot becomes `Refused` without a task.
    fn refuse(self, why: RedeemError) {
        let mut st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some(wait) = st
            .invite_wait
            .as_mut()
            .filter(|w| w.invite_gen == self.invite_gen)
        else {
            return;
        };
        wait.view.state = InviteJoinState::Refused;
        wait.view.message = why.to_string();
        wait.task = None;
        drop(st);
        say("node", format!("joining by invite was rejected: {why}"));
    }
}

/// One redeem attempt with `owner` on its own ephemeral transport, restarted on a new one when the tunnel
/// interface name changes.
async fn attempt(
    head: &InviteHead,
    peers: &[PeerAddr],
    net: Option<&Arc<crate::transport::net::mem::MemNet>>,
    owner: NodeSecret,
) -> Result<NetworkKey, RedeemError> {
    let opts = RedeemOpts::for_head(head);
    let iface = crate::transport::net_hyper::iface_hook::tunnel_iface();
    following(&iface, POLL, || async {
        let transport = crate::node::bind_ephemeral(net)
            .await
            .map_err(|e| RedeemError::Bind(format!("{e:#}")))?;
        redeem(head, peers, &opts, &|_| {}, transport, &owner).await
    })
    .await
}

/// Clears the slot of this generation; `false` — it has already been replaced or cancelled.
fn release(ctl_shared: &NodeCtlShared, invite_gen: u64) -> bool {
    let mut st = ctl_shared
        .ctl_state
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mine = st
        .invite_wait
        .as_ref()
        .is_some_and(|w| w.invite_gen == invite_gen);
    if mine {
        st.invite_wait = None;
    }
    mine
}

#[cfg(test)]
#[path = "invite_wait_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "invite_wait_error_tests.rs"]
mod error_tests;

#[cfg(test)]
#[path = "invite_wait_rekey_tests.rs"]
mod rekey_tests;
