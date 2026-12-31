//! Events of the replica's broadcast topic: peers, other entries, lag, closing.

use super::entry::{check, WireEntry};
use super::quota::Merged;
use super::replica::MeshReplica;
use super::wire::{decode_push, PROTO_VERSION};
use crate::clock::unix_micros;
use crate::transport::net::id::PeerId;
use crate::transport::net::replica::ReplicaEvent;
use crate::transport::net::SwarmEvent;
use std::sync::Arc;

/// An entry with `ts_micros` further ahead than this limit is a reason for a log line, but not for refusal.
const FAR_AHEAD_MICROS: u64 = 10 * 60 * 1_000_000;

impl MeshReplica {
    pub(super) fn on_swarm(self: &Arc<Self>, ev: SwarmEvent) {
        match ev {
            SwarmEvent::NeighborUp(peer) => self.neighbor(peer, true),
            SwarmEvent::NeighborDown(peer) => self.neighbor(peer, false),
            SwarmEvent::Received { from, msg } => self.received(from, &msg),
            SwarmEvent::Lagged => self.resync_all(),
            SwarmEvent::Closed(text) => tracing::warn!(
                "[sync] replica topic {} closed: {text}",
                self.id.fmt_short()
            ),
        }
    }

    /// A peer came or left; only the node with the smaller `PeerId` dials.
    fn neighbor(self: &Arc<Self>, peer: PeerId, up: bool) {
        self.set_neighbor(peer, up);
        self.emit(ReplicaEvent::Neighbor { peer, up });
        if up && self.wiring.me.as_bytes() < peer.as_bytes() {
            self.spawn_dial(peer);
        }
    }

    /// Broadcast packets were missed: reconciliation with all current peers.
    fn resync_all(self: &Arc<Self>) {
        for peer in self.neighbor_list() {
            self.spawn_dial(peer);
        }
    }

    /// Periodic reconciliation: only towards neighbors with a larger `PeerId`, so each pair is reconciled by one side.
    pub(super) fn resync_smaller(self: &Arc<Self>) {
        let me = self.wiring.me;
        for peer in self
            .neighbor_list()
            .into_iter()
            .filter(|p| me.as_bytes() < p.as_bytes())
        {
            self.spawn_resync(peer);
        }
    }

    /// Dials when packets to `peer` do not wake its radio. The session slot is taken after the wait, so
    /// `sync_with` works in the meantime.
    fn spawn_resync(self: &Arc<Self>, peer: PeerId) {
        let Some(membership) = self.net.topic_membership.get().cloned() else {
            return;
        };
        let owner = self.clone();
        crate::transport::net::task_label::spawn(async move {
            membership.radio_on(peer).await;
            if !owner.is_neighbor(peer) {
                return;
            }
            if let Some(slot) = owner.claim(peer) {
                owner.dial_session(peer, slot).await;
            }
        });
    }

    fn spawn_dial(self: &Arc<Self>, peer: PeerId) {
        let Some(slot) = self.claim(peer) else { return };
        let owner = self.clone();
        crate::transport::net::task_label::spawn(
            async move { owner.dial_session(peer, slot).await },
        );
    }

    /// Checks and merges the entries of one broadcast; returns whether the map changed and how many were refused.
    fn merge_push(&self, entries: Vec<WireEntry>) -> (bool, u32) {
        let (mut changed, mut rejected) = (false, 0u32);
        let far = unix_micros().saturating_add(FAR_AHEAD_MICROS);
        let known = self.wiring.known();
        let mut state = self.lock();
        let mut intake = state.intake(known);
        for w in entries {
            let Ok(author) = check(&self.id, &w) else {
                rejected += 1;
                continue;
            };
            self.warn_far_ahead(author, w.ts_micros, far);
            let merged = state.merge_limited(w, &mut intake);
            changed |= merged == Merged::Changed;
            rejected += u32::from(merged == Merged::Refused);
        }
        (changed, rejected)
    }

    fn warn_far_ahead(&self, author: PeerId, ts_micros: u64, far: u64) {
        if ts_micros > far && self.first_warning(author) {
            tracing::warn!("[sync] author {author}'s clock is far ahead (entry {ts_micros} µs)");
        }
    }

    /// A live broadcast from another node: signature check, merge, `RemoteChange`, deferred save.
    fn received(&self, from: PeerId, msg: &[u8]) {
        let Ok(push) = decode_push(msg) else {
            return tracing::warn!("[sync] corrupt broadcast from {from}");
        };
        if push.version != PROTO_VERSION || push.replica != self.id.0 {
            return;
        }
        let (changed, rejected) = self.merge_push(push.entries);
        if rejected > 0 {
            tracing::warn!("[sync] dropped {rejected} entries from {from}: bad signature or limit");
        }
        if changed {
            self.emit(ReplicaEvent::RemoteChange);
            self.saver.save_debounced(self.state.clone());
        }
    }
}

// Paused-clock tests need tokio test-util, which only the node layer enables.
#[cfg(all(test, feature = "net-hyper"))]
#[path = "replica_resync_tests.rs"]
mod resync_tests;
