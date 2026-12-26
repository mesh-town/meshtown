//! Cutting an open stream when the owner closes the access.
//!
//! What it does: runs the work of a stream next to a wait for "the access is gone"; the work is dropped
//! when the wait ends first (`splice` stops both copy halves by itself).
//! What it does not do: it does not know ports; the caller gives a check function (sites use it too).

use std::future::Future;

use tokio::sync::watch;

use super::server::PortServer;
use super::sites::SitesTable;
use super::table::{PublishedPortsTable, Share};
use super::target::ShareTarget;
use super::types::{Audience, Proto};
use crate::members::membership::Members;
use crate::transport::net::PeerId;

/// The two counters that a stream in service waits on: the list of ports and the list of members.
pub(crate) struct Changes {
    ports: watch::Receiver<u64>,
    members: watch::Receiver<u64>,
}

impl Changes {
    /// Subscribes to both counters and reads the share of a port. Call it BEFORE the first read of the
    /// access (the share and the member check): a change after the read is then never lost.
    pub(crate) fn subscribe(
        members: &Members,
        table: &PublishedPortsTable,
        (proto, port): (Proto, u16),
    ) -> (Changes, Option<Share>) {
        let members = members.access().changes();
        let (ports, share) = table.watch_share(proto, port);
        (Changes::of(ports, members), share)
    }

    /// The same for a site: subscribes to the member list and to the sites table, then reads the audience
    /// of a name and port under the lock of the table. Call it BEFORE the first permission check.
    pub(crate) fn subscribe_site(
        members: &Members,
        sites: &SitesTable,
        (name, port): (&str, u16),
    ) -> (Changes, Option<Audience>) {
        let members = members.access().changes();
        let (ports, audience) = sites.watch_audience(name, port);
        (Changes::of(ports, members), audience)
    }

    /// From two counters of replacements: the access value of the service (`own`) and the member list.
    pub(crate) fn of(own: watch::Receiver<u64>, members: watch::Receiver<u64>) -> Changes {
        Changes {
            ports: own,
            members,
        }
    }

    /// Ends at the next change of either list; never ends if both lists are gone.
    async fn next(&mut self) {
        tokio::select! {
            () = wake(&mut self.ports) => {},
            () = wake(&mut self.members) => {},
        }
    }
}

async fn wake(counter: &mut watch::Receiver<u64>) {
    if counter.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Runs `work`. After each change of `changes` it calls `still_open`; when that says no, `work` is dropped
/// and the result is `None`. A closed access wins over `work`, also when both are ready.
pub(crate) async fn until_withdrawn<T>(
    changes: &mut Changes,
    still_open: impl Fn() -> bool,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = access_lost(changes, still_open) => None,
        done = work => Some(done),
    }
}

/// Ends when a change leaves no access.
async fn access_lost(changes: &mut Changes, still_open: impl Fn() -> bool) {
    loop {
        changes.next().await;
        if !still_open() {
            return;
        }
    }
}

/// The check for a port: the list of members still allows the peer, the peer is still in the audience,
/// the target is the same. A new name, a change of another port or a short loss of the link keeps the access.
pub(super) fn access_check(
    server: &PortServer,
    peer: PeerId,
    proto: Proto,
    port: u16,
    target: ShareTarget,
) -> impl Fn() -> bool {
    let (table, members): (PublishedPortsTable, Members) =
        (server.table.clone(), server.members.clone());
    move || {
        let share = table.share_of(proto, port);
        let allowed = share.as_ref().is_some_and(|s| s.audience.includes(&peer));
        allowed && share.is_some_and(|s| s.target == target) && members.access().allows(peer)
    }
}

#[cfg(test)]
#[path = "withdraw_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "withdraw_member_tests.rs"]
mod member_tests;
