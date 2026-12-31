//! The verdict view: a cheap shared handle through which the handshake, the connection registry and the
//! web layer ask "may this node be my neighbour".
//!
//! What it does: holds the latest published verdicts, answers `check`, tells which nodes were denied for
//! the first time on each publication, and keeps the last refusal per node for the status page.
//! What it doesn't do: no tally, no replica, no I/O; closing connections is `Members::cut`.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crate::members::access::tally::{How, Ledger};

pub use super::deny::Deny;
use crate::clock::unix_secs;
use crate::transport::net::PeerId;

/// Close code of a connection refused by the membership list.
pub const ACCESS_CLOSE_CODE: u32 = 403;
const MAX_REFUSALS: usize = 64;

/// Which side refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Me,
    Them,
}

/// The last refusal seen for a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub side: Side,
    pub deny: Deny,
    pub at_unix: u64,
}

impl Refusal {
    fn excludes_me(&self) -> bool {
        self.side == Side::Them && self.deny == Deny::Excluded
    }

    fn now(side: Side, deny: Deny) -> Refusal {
        Refusal {
            side,
            deny,
            at_unix: unix_secs(),
        }
    }
}

/// Everything `check` needs, computed by the watcher.
#[derive(Clone, Debug)]
pub struct Verdicts {
    pub me: PeerId,
    pub ledger: Arc<Ledger>,
    pub blocks: BTreeSet<PeerId>,
}

impl Verdicts {
    /// The decision for one node, in the fixed order of the contract.
    pub fn check(&self, peer: PeerId) -> Result<(), Deny> {
        if peer != self.me && self.ledger.how_excluded(&self.me) == Some(How::Left) {
            return Err(Deny::Left);
        }
        self.check_neighbour(peer)
    }

    /// The decision about the other node alone: it does not look at whether this node has left.
    pub fn check_neighbour(&self, peer: PeerId) -> Result<(), Deny> {
        if peer == self.me {
            return Ok(());
        }
        match self.early_deny(peer) {
            Some(deny) => Err(deny),
            None => self.check_listed(peer),
        }
    }

    /// The first refusal in contract order.
    fn early_deny(&self, peer: PeerId) -> Option<Deny> {
        let l = &self.ledger;
        let table = [
            (l.excluded.contains_key(&peer), Deny::Excluded),
            (self.blocks.contains(&peer), Deny::Blocked),
        ];
        table.iter().find(|(hit, _)| *hit).map(|(_, deny)| *deny)
    }

    fn check_listed(&self, peer: PeerId) -> Result<(), Deny> {
        match self.ledger.is_member(&peer) {
            true => Ok(()),
            false => Err(Deny::Unlisted),
        }
    }

    /// Nodes this view has an opinion about.
    pub(super) fn known(&self) -> BTreeSet<PeerId> {
        let l = &self.ledger;
        let listed = l.admitted.iter().chain(l.excluded.keys());
        listed
            .chain(&self.blocks)
            .filter(|p| **p != self.me)
            .copied()
            .collect()
    }
}

/// Makes room in a full log. My own refusals go first: any stranger that dials adds one.
fn drop_over_cap(list: &mut Vec<(PeerId, Refusal)>) {
    if list.len() <= MAX_REFUSALS {
        return;
    }
    let mine = list.iter().position(|(_, r)| r.side == Side::Me);
    list.remove(mine.unwrap_or(0));
}

struct AccessViewShared {
    verdicts: Mutex<Option<Arc<Verdicts>>>,
    ready: tokio::sync::watch::Sender<bool>,
    refusals: Mutex<Vec<(PeerId, Refusal)>>,
    recompute: Arc<tokio::sync::Mutex<()>>,
    allowed: tokio::sync::watch::Sender<u64>,
    published: tokio::sync::watch::Sender<u64>,
}

/// Shared handle to the latest verdicts. `open` lets everyone in; `pending` waits for the first
/// publication (until then it lets everyone in too, but `ready` does not return).
#[derive(Clone)]
pub struct AccessView {
    inner: Arc<AccessViewShared>,
}

impl std::fmt::Debug for AccessView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessView")
            .field("ready", &*self.inner.ready.borrow())
            .finish()
    }
}

impl Default for AccessView {
    fn default() -> Self {
        Self::open()
    }
}

impl AccessView {
    fn with_ready(ready: bool) -> Self {
        let (tx, _) = tokio::sync::watch::channel(ready);
        AccessView {
            inner: Arc::new(AccessViewShared {
                verdicts: Mutex::new(None),
                ready: tx,
                refusals: Mutex::new(Vec::new()),
                recompute: Arc::new(tokio::sync::Mutex::new(())),
                allowed: tokio::sync::watch::channel(0).0,
                published: tokio::sync::watch::channel(0).0,
            }),
        }
    }

    /// Lets everyone in; ready at once.
    pub fn open() -> Self {
        Self::with_ready(true)
    }

    /// Not ready until the first `publish`.
    pub fn pending() -> Self {
        Self::with_ready(false)
    }

    /// Returns once the view is ready (immediately for `open`).
    pub async fn ready(&self) {
        let mut rx = self.inner.ready.subscribe();
        let _ = rx.wait_for(|ready| *ready).await;
    }

    /// Replaces the verdicts; returns the nodes denied now that were not denied by the previous view.
    /// When the new view lets in a node the previous one denied, the `allowed_changes` counter grows;
    /// the `changes` counter grows every time.
    pub fn publish(&self, v: Verdicts) -> Vec<(PeerId, Deny)> {
        let new = Arc::new(v);
        let old = self.inner.verdicts.lock().unwrap().replace(new.clone());
        self.inner.ready.send_replace(true);
        self.drop_stale_refusals(&new, old.as_deref());
        if !new.newly_allowed(old.as_deref()).is_empty() {
            self.inner.allowed.send_modify(|g| *g += 1);
        }
        self.inner.published.send_modify(|g| *g += 1);
        new.newly_denied(old.as_deref())
    }

    /// A counter that grows at every publication, after the verdicts are replaced. A holder of a long
    /// task asks `allows` again after each change.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.published.subscribe()
    }

    /// Ends after a change of `changes` that leaves the peer without access (`allowed` says no). A change
    /// that keeps the access does not end it. Never ends if the counter has no sender.
    pub async fn until_denied(
        changes: &mut tokio::sync::watch::Receiver<u64>,
        allowed: impl Fn() -> bool,
    ) {
        loop {
            if changes.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
            if !allowed() {
                return;
            }
        }
    }

    /// A counter that grows each time a publication lets in a node the previous view denied.
    pub fn allowed_changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.allowed.subscribe()
    }

    /// The decision for one node; everyone passes while no verdicts are published.
    pub fn check(&self, peer: PeerId) -> Result<(), Deny> {
        match self.verdicts() {
            Some(v) => v.check(peer),
            None => Ok(()),
        }
    }

    /// `Verdicts::check_neighbour`; everyone passes while no verdicts are published.
    pub fn check_neighbour(&self, peer: PeerId) -> Result<(), Deny> {
        match self.verdicts() {
            Some(v) => v.check_neighbour(peer),
            None => Ok(()),
        }
    }

    pub fn allows(&self, peer: PeerId) -> bool {
        self.check(peer).is_ok()
    }

    /// Whether `peer` does not accept this node: the list excludes this node, or the last answer of the peer was
    /// a refusal.
    pub(crate) fn denied_by(&self, peer: PeerId) -> bool {
        let excluded = |v: Arc<Verdicts>| v.ledger.excluded.contains_key(&v.me);
        let refused = |(p, r): &(PeerId, Refusal)| *p == peer && r.side == Side::Them;
        self.verdicts().is_some_and(excluded) || self.refusals().iter().any(refused)
    }

    /// Whether an admin of the list turned this node away as excluded. Only an admin counts: it can exclude
    /// this node by one record, so its refusal gives it no new power. A member has no such power.
    pub(crate) fn excluded_by_admin(&self) -> bool {
        let refusals = self.refusals();
        self.verdicts().is_some_and(|v| {
            let by_admin = |(p, r): &(PeerId, Refusal)| r.excludes_me() && v.ledger.is_admin(p);
            refusals.iter().any(by_admin)
        })
    }

    pub fn verdicts(&self) -> Option<Arc<Verdicts>> {
        self.inner.verdicts.lock().unwrap().clone()
    }

    /// Remembers the latest refusal for the node; at most 64 nodes are kept.
    pub fn note_refusal(&self, peer: PeerId, side: Side, deny: Deny) {
        let mut list = self.inner.refusals.lock().unwrap();
        list.retain(|(p, _)| *p != peer);
        list.push((peer, Refusal::now(side, deny)));
        drop_over_cap(&mut list);
    }

    /// Forgets that a refusal was noted for the node.
    pub fn clear_refusal(&self, peer: PeerId) {
        self.retain_refusals(|(p, _)| *p != peer);
    }

    /// Drops my own refusals that no longer hold. When news lets this node in, also drops the refusals that
    /// call it excluded: one that still holds comes back with the next dial.
    fn drop_stale_refusals(&self, new: &Verdicts, old: Option<&Verdicts>) {
        let let_in = new.let_in_by_news(old);
        self.retain_refusals(|(p, r)| match r.side {
            Side::Them => !(let_in && r.excludes_me()),
            Side::Me => new.check(*p) == Err(r.deny),
        });
    }

    fn retain_refusals(&self, keep: impl FnMut(&(PeerId, Refusal)) -> bool) {
        self.inner.refusals.lock().unwrap().retain(keep);
    }

    pub fn refusals(&self) -> Vec<(PeerId, Refusal)> {
        self.inner.refusals.lock().unwrap().clone()
    }

    /// Serialises recomputations of the verdicts.
    pub fn recompute_lock(&self) -> Arc<tokio::sync::Mutex<()>> {
        self.inner.recompute.clone()
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
