//! A relay of a member that serves wakes the dialers that wait for the next dial.
//!
//! Two nodes behind NAT may fail to open a direct path. Later a member with a public address starts a relay. The
//! dialers then sit in a long pause. This task watches the `relay/v1` records and signals when a member
//! shows a relay that serves: a relay key not seen before, a record back after a tombstone, or the same
//! record written again with a newer time. A relay writes its record only after it serves, so a restarted
//! relay signals when it is ready. A known relay with a new address gives no signal, so the dials do not
//! repeat on every change. The record of a non-member is only remembered, without a signal.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bytes::Bytes;
use tokio::sync::{broadcast::error::RecvError, watch};

use crate::members::membership::Members;
use crate::node::start::relay_candidates::{decode_relay_value, RELAY_ADVERT_KEY};
use crate::transport::net::{live, PeerId, Replica, ReplicaEntry, ReplicaEvent};

/// The live relay record of an author: the value and the write time in microseconds.
type Advert = (Bytes, u64);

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

/// `true` if the record of a member shows a relay that serves: its key is not in `seen`, the author had no live
/// record before, or the same value comes with a newer time. A new value with a known key gives `false`.
pub(super) fn relay_serves_again(
    seen: &HashSet<[u8; 32]>,
    last: &HashMap<PeerId, Advert>,
    now: &HashMap<PeerId, Advert>,
    members: &Members,
    me: PeerId,
) -> bool {
    let values: HashMap<PeerId, Bytes> = now.iter().map(|(a, (v, _))| (*a, v.clone())).collect();
    !new_relay_keys(seen, &values, members, me).is_empty()
        || now
            .iter()
            .filter(|(author, _)| **author != me && members.is_member(**author))
            .filter(|(_, advert)| decode_relay_value(&advert.0).is_some())
            .any(|(author, advert)| is_back_or_rewritten(last.get(author), advert))
}

fn is_back_or_rewritten(before: Option<&Advert>, now: &Advert) -> bool {
    match before {
        None => true,
        Some(old) => old.0 == now.0 && now.1 > old.1,
    }
}

/// The live relay records per author, other than `me`.
async fn read_adverts(replica: &dyn Replica, me: PeerId) -> Option<HashMap<PeerId, Advert>> {
    let entries = replica.scan(RELAY_ADVERT_KEY).await.ok()?;
    Some(
        live(entries)
            .into_iter()
            .filter(|e: &ReplicaEntry| e.key == RELAY_ADVERT_KEY && e.author != me)
            .map(|e| (e.author, (e.value, e.ts_micros)))
            .collect(),
    )
}

/// Reads the adverts, updates `last` and `seen`; `true` if a member relay serves again.
async fn learn(
    replica: &dyn Replica,
    members: &Members,
    me: PeerId,
    seen: &mut HashSet<[u8; 32]>,
    last: &mut HashMap<PeerId, Advert>,
) -> bool {
    let Some(now) = read_adverts(replica, me).await else {
        return false;
    };
    let wake = relay_serves_again(seen, last, &now, members, me);
    seen.extend(
        now.values()
            .filter_map(|(v, _)| decode_relay_value(v).map(|(key, _)| key)),
    );
    *last = now;
    wake
}

/// Sends a signal on `tx` for every remote change that shows a relay that serves: a new key, a record back after
/// a tombstone, or the same record written again. The first read only fills the memory. The task ends when
/// the event channel closes.
pub(super) async fn watch_relay_adverts(
    replica: Arc<dyn Replica>,
    members: Members,
    me: PeerId,
    tx: watch::Sender<u64>,
) {
    let mut events = replica.subscribe();
    let (mut seen, mut last) = (HashSet::new(), HashMap::new());
    learn(&*replica, &members, me, &mut seen, &mut last).await;
    loop {
        match events.recv().await {
            Ok(ReplicaEvent::RemoteChange) | Err(RecvError::Lagged(_)) => {}
            Ok(_) => continue,
            Err(RecvError::Closed) => return,
        }
        if learn(&*replica, &members, me, &mut seen, &mut last).await {
            tx.send_modify(|n| *n += 1);
        }
    }
}

#[cfg(test)]
#[path = "relay_wake_tests.rs"]
mod tests;
