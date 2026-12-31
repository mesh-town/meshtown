//! Tests of the own entry time of the `mem` replica.

use super::*;
use crate::transport::net::contract::secret;
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_NET};

#[tokio::test]
async fn own_entry_at_the_last_time_does_not_panic_on_the_next_write() {
    // given: an own entry with the greatest time, received from a peer
    let ctx = SyncCtx {
        secret: secret(3),
        network_seed: [9; 32],
        store_dir: None,
    };
    let net = MemSyncNet::new();
    let replica = net.backend(ctx).replica_mem(REPLICA_NET).unwrap();
    let me = secret(3).peer_id();
    replica.put_raw(ReplicaEntry {
        author: me,
        key: b"k".to_vec(),
        value: Bytes::from_static(b"old"),
        ts_micros: u64::MAX,
    });
    // when: the key is written again
    replica
        .set_own(b"k", Bytes::from_static(b"new"))
        .await
        .unwrap();
    // then: the time stays at the greatest value
    let got = replica.get(me, b"k").await.unwrap().unwrap();
    assert_eq!((got.value.as_ref(), got.ts_micros), (&b"new"[..], u64::MAX));
}
