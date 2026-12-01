//! The size cap shared by the per-peer books (`relay::book`, `transport::hints`): at most `MAX_BOOK_PEERS` peers,
//! the one touched longest ago is dropped on overflow.

use crate::transport::net::id::PeerId;
use std::collections::HashMap;

/// How many peers a book remembers.
pub(super) const MAX_BOOK_PEERS: usize = 256;

/// Makes room for `target`: a full book drops the entry with the smallest `touched`; a known peer needs no room.
pub(super) fn make_room<E>(
    peers: &mut HashMap<PeerId, E>,
    target: PeerId,
    touched: impl Fn(&E) -> u64,
) {
    if peers.contains_key(&target) || peers.len() < MAX_BOOK_PEERS {
        return;
    }
    let oldest = peers.iter().min_by_key(|(_, e)| touched(e));
    let oldest = oldest.map(|(id, _)| *id);
    oldest.into_iter().for_each(|id| {
        peers.remove(&id);
    });
}
