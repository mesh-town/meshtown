//! A new relay in the shared document wakes the members that wait for the next dial.
//!
//! Two nodes behind NAT may fail to open a direct path. Later a member with a public address starts a relay. The
//! dialers then sit in a long pause. This task watches the `relay/v1` records and signals when a relay key
//! appears that the node has not seen yet. A known relay with a new address gives no signal, so the dials
//! do not repeat on every change.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bytes::Bytes;
use tokio::sync::{broadcast::error::RecvError, watch};

use crate::members::membership::Members;
use crate::node::node_state::read_values;
use crate::node::start::relay_candidates::{decode_relay_value, RELAY_ADVERT_KEY};
use crate::transport::net::{PeerId, Replica, ReplicaEvent};

/// The relay keys of live, admitted members other than `me` that are not in `seen`.
pub(super) fn new_relay_keys(
    seen: &HashSet<[u8; 32]>,
    adverts: &HashMap<PeerId, Bytes>,
    members: &Members,
    me: PeerId,
) -> Vec<[u8; 32]> {
    let mut keys: Vec<[u8; 32]> = adverts
        .iter()
        .filter(|(author, _)| **author != me && members.is_member(**author))
        .filter_map(|(_, value)| decode_relay_value(value).map(|(key, _)| key))
        .filter(|key| !seen.contains(key))
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

/// Reads the adverts and adds the new keys to `seen`; `true` if there was a new key.
async fn learn(
    replica: &dyn Replica,
    members: &Members,
    me: PeerId,
    seen: &mut HashSet<[u8; 32]>,
) -> bool {
    let Ok(adverts) = read_values(replica, RELAY_ADVERT_KEY).await else {
        return false;
    };
    let keys = new_relay_keys(seen, &adverts, members, me);
    seen.extend(keys.iter().copied());
    !keys.is_empty()
}

/// Sends a signal on `tx` for every remote change that brings a relay key not seen before. The first read
/// only fills the set. The task ends when the event channel closes.
pub(super) async fn watch_relay_adverts(
    replica: Arc<dyn Replica>,
    members: Members,
    me: PeerId,
    tx: watch::Sender<u64>,
) {
    let mut events = replica.subscribe();
    let mut seen = HashSet::new();
    learn(&*replica, &members, me, &mut seen).await;
    loop {
        match events.recv().await {
            Ok(ReplicaEvent::RemoteChange) | Err(RecvError::Lagged(_)) => {}
            Ok(_) => continue,
            Err(RecvError::Closed) => return,
        }
        if learn(&*replica, &members, me, &mut seen).await {
            tx.send_modify(|n| *n += 1);
        }
    }
}

#[cfg(test)]
#[path = "relay_wake_tests.rs"]
mod tests;
