//! The service gate of the stack: an owner decides which peer may use which service. The stack asks on every
//! dial and accept and keeps the list of live connections, so a later change of the decision can close them.

use super::stack::NetStack;
use crate::transport::net::id::PeerId;
use crate::transport::net::service::ServiceId;
use crate::transport::net::transport::PeerConn;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError, RwLock, Weak};

/// The close frame of a refused connection.
pub struct CloseWith {
    pub code: u32,
    pub reason: &'static [u8],
}

/// `Err` — the peer may not use the service. It must not hold a `NetStack`.
pub type ServiceGate = Arc<dyn Fn(PeerId, ServiceId) -> Result<(), CloseWith> + Send + Sync>;

/// The gate and the live connections of all transports of one stack.
#[derive(Default)]
pub(super) struct GatedConns {
    gate: RwLock<Option<ServiceGate>>,
    live: Mutex<Vec<(ServiceId, Weak<dyn PeerConn>)>>,
}

impl GatedConns {
    fn set_gate(&self, gate: ServiceGate) {
        *self.gate.write().unwrap_or_else(PoisonError::into_inner) = Some(gate);
    }

    /// Without a gate everyone passes.
    pub(super) fn check(&self, peer: PeerId, svc: ServiceId) -> Result<(), CloseWith> {
        // The gate runs outside the lock.
        let gate = self.gate.read().unwrap_or_else(PoisonError::into_inner);
        let gate = gate.clone();
        gate.map_or(Ok(()), |g| g(peer, svc))
    }

    /// Records the connection and then asks the gate; `false` — refused and closed.
    ///
    /// The order closes a race with a change of the decision. The changer publishes first and then walks
    /// the list. So either the walk finds this connection, or the gate here already sees the new decision.
    pub(super) fn admit(&self, svc: ServiceId, conn: &Arc<dyn PeerConn>) -> bool {
        self.remember(svc, conn);
        !self.refuse(svc, conn)
    }

    /// Closes the live connections that the gate refuses now and that are `due`; returns how many.
    fn close_refused(&self, due: impl Fn(PeerId, ServiceId) -> bool) -> usize {
        let live = self.open_conns().into_iter();
        let due = live.filter(|(svc, conn)| due(conn.peer(), *svc));
        due.filter(|(svc, conn)| self.refuse(*svc, conn)).count()
    }

    /// The peers with an open connection of `svc` that the gate refuses now.
    fn refused_on(&self, svc: ServiceId) -> BTreeSet<PeerId> {
        let live = self.open_conns().into_iter().filter(|(s, _)| *s == svc);
        let peers = live.map(|(_, conn)| conn.peer());
        peers.filter(|p| self.check(*p, svc).is_err()).collect()
    }

    /// Closes the connection if the gate refuses it.
    fn refuse(&self, svc: ServiceId, conn: &Arc<dyn PeerConn>) -> bool {
        let verdict = self.check(conn.peer(), svc);
        verdict.map_err(|c| conn.close(c.code, c.reason)).is_err()
    }

    fn remember(&self, svc: ServiceId, conn: &Arc<dyn PeerConn>) {
        let mut live = self.live.lock().unwrap_or_else(PoisonError::into_inner);
        live.retain(|(_, c)| c.upgrade().is_some_and(|c| !c.is_closed()));
        live.push((svc, Arc::downgrade(conn)));
    }

    /// A copy of the open connections, so that they are closed outside the lock.
    fn open_conns(&self) -> Vec<(ServiceId, Arc<dyn PeerConn>)> {
        let live = self.live.lock().unwrap_or_else(PoisonError::into_inner);
        let held = live.iter().filter_map(|(s, c)| Some((*s, c.upgrade()?)));
        held.filter(|(_, c)| !c.is_closed()).collect()
    }
}

impl NetStack {
    /// From now on every dial and accept asks `gate`. Old connections wait for `close_refused`.
    pub fn set_service_gate(&self, gate: ServiceGate) {
        self.0.gated.set_gate(gate);
    }

    /// Whether the gate lets `peer` use `svc` now.
    pub fn lets(&self, peer: PeerId, svc: ServiceId) -> bool {
        self.0.gated.check(peer, svc).is_ok()
    }

    /// Closes the connections that the gate refuses now and that are `due`; returns how many.
    pub fn close_refused(&self, due: impl Fn(PeerId, ServiceId) -> bool) -> usize {
        self.0.gated.close_refused(due)
    }

    /// The peers with an open connection of `svc` that the gate refuses now.
    pub fn refused_on(&self, svc: ServiceId) -> BTreeSet<PeerId> {
        self.0.gated.refused_on(svc)
    }
}

#[cfg(test)]
#[path = "service_gate_tests.rs"]
mod tests;
