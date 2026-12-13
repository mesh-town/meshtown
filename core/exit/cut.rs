//! Cutting an exit connection when the list of members stops letting the peer in.
//!
//! What it does: waits for the next stream of a connection together with "the peer is denied now";
//! when the denial comes first it closes the connection, so every stream of it ends.
//! What it does not do: it does not look at a short loss of the link (`is_member`) and does not
//! cut when the exit is switched off.

use std::sync::Arc;

use tokio::sync::watch;

use crate::members::access::view::{AccessView, Deny, ACCESS_CLOSE_CODE};
use crate::members::membership::Members;
use crate::node::output::{say, short_peer_id};
use crate::transport::net::{PeerConn, PeerId, StreamPair};

/// The next stream of `conn`. `None` when the connection is over or when the peer is denied; in the second
/// case the connection is closed here with the reason of the denial. A denial wins over a ready stream.
///
/// `changes` must be subscribed BEFORE the first stream is accepted: a denial after that is never lost.
pub(super) async fn next_stream(
    conn: &Arc<dyn PeerConn>,
    members: &Members,
    changes: &mut watch::Receiver<u64>,
    peer: PeerId,
) -> Option<StreamPair> {
    let access = members.access();
    tokio::select! {
        biased;
        () = AccessView::until_denied(changes, || access.allows(peer)) => {
            close_denied(conn, &access, peer);
            None
        }
        pair = conn.accept() => pair.ok(),
    }
}

fn close_denied(conn: &Arc<dyn PeerConn>, access: &AccessView, peer: PeerId) {
    let deny = access.check(peer).err().unwrap_or(Deny::Refused);
    say(
        "exit",
        format!("{}: access closed, connection cut", short_peer_id(&peer)),
    );
    conn.close(ACCESS_CLOSE_CODE, deny.wire_reason());
}
