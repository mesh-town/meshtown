//! Cutting an open stream when the owner closes the access.
//!
//! What it does: runs the work of a stream next to a wait for "the access is gone"; the work is dropped
//! when the wait ends first (`splice` stops both copy halves by itself).
//! What it does not do: it does not know ports; the caller gives a check function (sites use it too).

use std::future::Future;

use tokio::sync::watch;

use super::server::PortServer;
use super::table::PublishedPortsTable;
use super::target::ShareTarget;
use super::types::Proto;
use crate::members::membership::Members;
use crate::transport::net::PeerId;

/// Runs `work`. After each change of `changes` it calls `still_open`; when that says no, `work` is dropped
/// and the result is `None`. `changes` must be subscribed before the first read of the access.
pub(crate) async fn until_withdrawn<T>(
    changes: &mut watch::Receiver<u64>,
    still_open: impl Fn() -> bool,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        done = work => Some(done),
        () = access_lost(changes, still_open) => None,
    }
}

/// Ends when a change leaves no access; never ends if the table is gone.
async fn access_lost(changes: &mut watch::Receiver<u64>, still_open: impl Fn() -> bool) {
    loop {
        if changes.changed().await.is_err() {
            return std::future::pending().await;
        }
        if !still_open() {
            return;
        }
    }
}

/// The check for a port: still a member, still in the audience, still the same target.
/// A new name or a change of another port keeps the access.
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
        allowed && share.is_some_and(|s| s.target == target) && members.is_member(peer)
    }
}

#[cfg(test)]
#[path = "withdraw_tests.rs"]
mod tests;
