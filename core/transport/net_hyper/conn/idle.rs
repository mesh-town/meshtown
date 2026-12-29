//! Idle state of one session: from the idle switch, from the table of node marks and from
//! the `Idle` frames of the other side. It tells the control loops of the session their mode and silence limit.
//! The `AUTH` and `INVITE` services are open before the handshake, so their sessions do not use the table mark
//! at the start: the mark can be from an old version of the node, and that version closes a session on an `Idle`
//! frame. The handshake confirms an `AUTH` session. An `INVITE` session has no handshake and never sends `Idle`.
//! The mark of a node that can fall asleep sends no frame, so all sessions use it at once.

use crate::transport::net::id::PeerId;
use crate::transport::net::idle::{changed, link_mode, IdleSwitch, IdleWatch, LinkIdle, LinkMode};
use crate::transport::net::service::{AUTH, INVITE};
use crate::transport::net_hyper::table::Sessions;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

/// Whether a session of the service can use the table mark before a handshake on it.
fn marked_at_start(service_name: &[u8]) -> bool {
    ![AUTH, INVITE]
        .iter()
        .any(|service| service.as_bytes() == service_name)
}

/// What can change the information the other side must get.
pub(super) struct IdleChanges {
    switch: watch::Receiver<bool>,
    aware: watch::Receiver<HashSet<PeerId>>,
    confirmed: watch::Receiver<bool>,
    sleepers: watch::Receiver<HashMap<PeerId, u64>>,
}

impl IdleChanges {
    /// Waits for a change of any source. Cancel safe: all the state is in the receivers.
    pub(super) async fn next(&mut self) {
        tokio::select! {
            _ = changed(&mut self.switch) => {}
            _ = changed(&mut self.aware) => {}
            _ = changed(&mut self.confirmed) => {}
            _ = changed(&mut self.sleepers) => {}
        }
    }
}

/// See `SessionIdle::limit_inputs`.
pub(super) struct LimitInputs {
    pub(super) peer: PeerId,
    pub(super) mode: watch::Receiver<LinkMode>,
    pub(super) sleepers: watch::Receiver<HashMap<PeerId, u64>>,
    pub(super) handshake: Option<u64>,
}

pub(super) struct SessionIdle {
    peer: PeerId,
    switch: watch::Receiver<bool>,
    beat: watch::Receiver<u64>,
    aware: watch::Receiver<HashSet<PeerId>>,
    /// The session can use the table mark of its peer.
    confirmed: watch::Sender<bool>,
    sleepers: watch::Receiver<HashMap<PeerId, u64>>,
    /// The handshake number of the peer at the start of the session.
    handshake_at_start: Option<u64>,
    peer_idle: AtomicBool,
    /// This session told the other side that this node is idle. A session that starts in idle mode has told
    /// nothing yet.
    told_idle: AtomicBool,
    mode: watch::Sender<LinkMode>,
}

impl SessionIdle {
    pub(super) fn new(
        source: &IdleSwitch,
        table: &Sessions,
        peer: PeerId,
        service_name: &[u8],
    ) -> SessionIdle {
        let idle = SessionIdle {
            peer,
            switch: source.watch(),
            beat: source.beat(),
            aware: table.idle_aware(),
            confirmed: watch::Sender::new(marked_at_start(service_name)),
            sleepers: table.sleepers(),
            handshake_at_start: table.sleepers().borrow().get(&peer).copied(),
            peer_idle: AtomicBool::new(false),
            told_idle: AtomicBool::new(false),
            mode: watch::Sender::new(LinkMode::Normal),
        };
        idle.recompute();
        idle
    }

    /// The switch and the table are as they were at the start of the session: a later change is still new
    /// to the reader.
    pub(super) fn changes(&self) -> IdleChanges {
        IdleChanges {
            switch: self.switch.clone(),
            aware: self.aware.clone(),
            confirmed: self.confirmed.subscribe(),
            sleepers: self.sleepers.clone(),
        }
    }

    /// The handshake on this session gave the mark of the peer. Call it after the table has the mark.
    pub(super) fn confirm(&self) {
        self.confirmed
            .send_if_modified(|confirmed| !std::mem::replace(confirmed, true));
    }

    pub(super) fn confirmed(&self) -> bool {
        *self.confirmed.borrow()
    }

    /// A later handshake can clear the mark in the table. The other side of this session still acts on the
    /// `Idle { on: true }` that it got: it sends no pings and waits for the end of the idle mode.
    pub(super) fn peer_aware(&self) -> bool {
        self.told_idle() || (self.confirmed() && self.aware.borrow().contains(&self.peer))
    }

    pub(super) fn told_idle(&self) -> bool {
        self.told_idle.load(Ordering::SeqCst)
    }

    pub(super) fn set_told_idle(&self, on: bool) {
        self.told_idle.store(on, Ordering::SeqCst);
    }

    pub(super) fn idle_here(&self) -> bool {
        *self.switch.borrow()
    }

    pub(super) fn set_peer_idle(&self, on: bool) {
        self.peer_idle.store(on, Ordering::SeqCst);
        self.recompute();
    }

    pub(super) fn watch(&self) -> IdleWatch {
        IdleWatch {
            mode: self.mode.subscribe(),
            beat: self.beat.clone(),
        }
    }

    /// Both control loops call this. The inputs are read under the lock of `mode`, so an old result
    /// cannot replace a newer one.
    pub(super) fn recompute(&self) {
        self.mode.send_if_modified(|mode| {
            let now = link_mode(LinkIdle {
                idle_here: self.idle_here(),
                peer_aware: self.peer_aware(),
                peer_idle: self.peer_idle.load(Ordering::SeqCst),
                peer_sleeper: self.sleepers.borrow().contains_key(&self.peer),
            });
            std::mem::replace(mode, now) != now
        });
    }

    /// What the deadline of a control stream read depends on: the mode, the handshakes of the peer and
    /// the handshake number at the start of the session.
    pub(super) fn limit_inputs(&self) -> LimitInputs {
        LimitInputs {
            peer: self.peer,
            mode: self.mode.subscribe(),
            sleepers: self.sleepers.clone(),
            handshake: self.handshake_at_start,
        }
    }
}
