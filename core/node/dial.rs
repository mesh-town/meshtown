//! Dialing a discovered member: starts an attempt, waits for the outcome, passes a failure on
//! and retries through `Redial` until the member is confirmed. With no linked member, no `hello` can wake a long
//! pause, so a member that answered is dialed at the ordinary cap.
//!
//! What it does: handles discovered addresses (`on_addr_found`), dial failures (`on_dial_failed`), connection
//! up and down (`on_peer_up`/`on_peer_down`), a `hello` heard through another member (`on_heard`), wakes the node loop at the time of the next retry
//! (`sleep_until_due`/`dial_due_peers`).
//! What it doesn't do: doesn't decide whether it's already a member — asks `Members`; doesn't run the handshake
//! itself, only starts `handshake::initiate` from `dial_peer`.
//! Links: `node::event_loop::run_node_loop` holds one `PeerDialer` for the whole node loop;
//! `node::redial::Redial` is the state of the pauses, with no network.

use std::collections::HashSet;
use std::time::Duration;

use crate::transport::net::{self, NetStack, PeerAddr, PeerId};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::members::access::view::Deny;
use crate::members::membership::MemberContext;
use crate::members::network_key::fill_random;
use crate::node::output::{say, short_peer_id};

use super::dial_outcome::{dialing_line, failure_line};
use super::dial_task::dial_peer;
use super::redial::{Failure, Redial};

pub(super) use super::dial_outcome::{DialFailed, DialRefusal};

/// Dialing every known member that isn't connected yet: addresses from `on_addr_found`, failures from
/// the `DialFailed` channel, retries by the `Redial` deadline.
pub(super) struct PeerDialer {
    me: PeerId,
    stack: NetStack,
    ctx: MemberContext,
    redial: Redial,
    failed_tx: mpsc::UnboundedSender<DialFailed>,
}

impl PeerDialer {
    pub(super) fn new(
        me: PeerId,
        stack: NetStack,
        ctx: MemberContext,
        failed_tx: mpsc::UnboundedSender<DialFailed>,
    ) -> PeerDialer {
        PeerDialer {
            me,
            stack,
            ctx,
            redial: Redial::default(),
            failed_tx,
        }
    }

    /// Handles an address found outside (invite, cache, DHT): skips our own id and an address that no
    /// transport can dial, otherwise, if `Redial` allows, starts a dial right away
    /// (`NetStack::connect_addr` supplies the transport hints).
    pub(crate) fn on_addr_found(&mut self, addr: PeerAddr) {
        if addr.id == self.me {
            return;
        }
        // a bad address would overwrite in `Redial` the address found by another source; `hyper` dials by key
        if !self.stack.can_reach(&addr) {
            return;
        }
        if let Some((addr, attempt)) = self.redial.found(addr) {
            self.start_dial(addr, attempt);
        }
    }

    /// Starts a dial if `Members` allows it. It starts no dial in two cases. First, the id is already a member
    /// or is already being dialed in another way: the outcome comes with its own `Up` or `DialFailed`, not through
    /// this retry. Second, the transport is closed (the node is stopping or switching networks): the connection
    /// cannot come up, and a log line would be false.
    fn start_dial(&mut self, addr: PeerAddr, attempt: u32) {
        if self.stack.is_closed() {
            return;
        }
        let peer = addr.id;
        if self.ctx.members.try_begin_dial(peer) {
            self.redial.started(peer);
            say("auth", dialing_line(&peer, attempt));
            crate::node::output::spawn(dial_peer(
                self.stack.clone(),
                addr,
                self.ctx.clone(),
                attempt,
                self.failed_tx.clone(),
            ));
        } else {
            self.redial.up(peer);
        }
    }

    /// Handles a dial failure: the member is already confirmed another way (an incoming counter-call) —
    /// just cancels the retry without a line; otherwise counts the next attempt and pause, with a line
    /// on the first three attempts, on powers of two and after a dial that a `hello` started.
    /// A refusal by our own list skips the ladder: see `wait_until_allowed`.
    pub(super) fn on_dial_failed(&mut self, f: DialFailed) {
        if self.ctx.members.is_member(f.peer) {
            self.redial.up(f.peer);
            return;
        }
        match f.refusal {
            DialRefusal::ByUs(_) => self.wait_until_allowed(&f),
            DialRefusal::ByPeer(Deny::Unlisted) => self.back_off(&f, Failure::Unlisted),
            _ => {
                let alone = self.ctx.members.count() == 0;
                self.back_off(&f, Failure::of_path(f.answered, alone));
            }
        }
    }

    /// Counts the next attempt and pause; `failure_line` decides whether to write a line.
    fn back_off(&mut self, f: &DialFailed, why: Failure) {
        let counter = self.redial.is_counter_dial(f.peer);
        let heard = self.redial.is_heard_dial(f.peer);
        let (attempt, pause) = self
            .redial
            .failed(f.peer, Instant::now(), random_u32(), why);
        if let Some(line) = failure_line(&f.peer, &f.reason, attempt, pause, counter, heard) {
            say("auth", line);
        }
    }

    /// Our own list refused the peer: no pause ladder, the dial waits until access allows it.
    fn wait_until_allowed(&mut self, f: &DialFailed) {
        say(
            "auth",
            format!("{}; redialing once access allows it", f.reason),
        );
        let allowed = self.ctx.members.access().allows(f.peer);
        self.redial.refused_by_us(f.peer, Instant::now(), allowed);
    }

    pub(super) fn dial_due_peers(&mut self) {
        for (addr, attempt) in self.redial.take_due(Instant::now()) {
            self.start_dial(addr, attempt);
        }
    }

    pub(super) fn next_redial_at(&self) -> Option<Instant> {
        self.redial.next_due()
    }

    /// The member is confirmed (own `Up`) — cancels the retry.
    pub(super) fn on_peer_up(&mut self, peer: PeerId) {
        self.redial.up(peer);
    }

    /// Access was lifted for someone: every idle id that is now allowed and not connected is due at once.
    /// Starts nothing itself — the dial begins on the next loop turn through `RedialDue`.
    pub(super) fn on_access_allowed(&mut self) {
        if self.stack.is_closed() {
            return;
        }
        let members = &self.ctx.members;
        let wake = |id: PeerId| members.access().allows(id) && !members.is_member(id);
        for id in self.redial.wake_idle(Instant::now(), wake) {
            let line = format!("{}: access allowed again, redialing", short_peer_id(&id));
            say("auth", line);
        }
    }

    /// A relay of a member serves (new key, record back after a tombstone, or record written again): every waiting id is due at once, the failure counts stay.
    /// Starts nothing itself — the dial begins on the next loop turn through `RedialDue`.
    pub(super) fn on_relay_added(&mut self) {
        if self.stack.is_closed() {
            return;
        }
        for id in self.redial.wake_waiting(Instant::now()) {
            let line = format!(
                "{}: relay of a member is serving, redialing",
                short_peer_id(&id)
            );
            say("auth", line);
        }
    }

    /// An incoming handshake from `peer` failed: if its retry is waiting and it may be dialed, dial it now
    /// (the other side is evidently trying to reach us, so a counter-call has a good chance).
    pub(super) fn on_incoming_failed(&mut self, peer: PeerId) {
        if self.stack.is_closed() {
            return;
        }
        let members = &self.ctx.members;
        if members.is_member(peer) || !members.access().allows(peer) {
            return;
        }
        if self.redial.incoming_failed(peer, Instant::now()) {
            let line = format!(
                "{}: incoming call failed, redialing now",
                short_peer_id(&peer)
            );
            say("auth", line);
        }
    }

    /// A `hello` of the node with the short id `short` arrived, perhaps through another member: if we are not
    /// connected to it and may dial it, its waiting retry becomes due now (`Redial::heard`).
    pub(super) fn on_heard(&mut self, short: &str) {
        if self.stack.is_closed() {
            return;
        }
        let members = &self.ctx.members;
        for peer in self.redial.with_short_id(short) {
            if members.is_member(peer) || !members.access().allows(peer) {
                continue;
            }
            if self.redial.heard(peer, Instant::now()) {
                let line = format!("{short}: heard through another member, redialing");
                say("auth", line);
            }
        }
    }

    /// The prune cut these members from the cache — a repeated dial forgets them.
    pub(super) fn forget_pruned_peers(&mut self, ids: &HashSet<PeerId>) {
        self.redial.forget(ids);
    }

    /// The connection to the member is broken (`Down`) — schedules the first retry and writes a line.
    /// The transport is already closed (node stop or `Cmd::Switch`) — schedules no retry and writes no
    /// line: there won't be a dial anyway, and a "redialing" line would be false — these `Down`s
    /// come from closing the stack, not from the member vanishing.
    pub(super) fn on_peer_down(&mut self, peer: PeerId, reason: &str) {
        if self.stack.is_closed() {
            return;
        }
        let pause = self.pause_after_down(peer, reason);
        if self.ctx.members.count() == 0 {
            self.redial.shorten_answered(Instant::now());
        }
        say(
            "auth",
            format!(
                "{}: connection lost, redialing in {} s",
                short_peer_id(&peer),
                pause.as_secs()
            ),
        );
    }
}

impl PeerDialer {
    /// Schedules a retry after a member vanishes: a network change (`net::NET_CHANGED` at the end of the reason) -
    /// right away, otherwise the usual first pause. Returns the pause for the log line.
    fn pause_after_down(&mut self, peer: PeerId, reason: &str) -> Duration {
        let now = Instant::now();
        if reason.ends_with(net::NET_CHANGED) {
            return self.redial.down_now(peer, now);
        }
        self.redial.down(peer, now, random_u32())
    }
}

/// Sleeps until the time of the next retry; no deadline — never wakes (the `select!` branch
/// stays silent until `Redial` schedules the first retry).
pub(super) async fn sleep_until_due(due: Option<Instant>) {
    match due {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending::<()>().await,
    }
}

/// Four random bytes into a `u32`; a generator failure gives zero.
fn random_u32() -> u32 {
    let mut bytes = [0u8; 4];
    let _ = fill_random(&mut bytes);
    u32::from_le_bytes(bytes)
}

#[cfg(test)]
#[path = "dial_peer_tests.rs"]
mod peer_tests;

#[cfg(test)]
#[path = "dial_heard_tests.rs"]
mod heard_tests;
