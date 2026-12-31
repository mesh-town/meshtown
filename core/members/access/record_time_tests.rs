//! Tests of the time of own list records written by `ensure` and `rewrite`.

use super::support_tests::{admit_of, exclude_witness_of};
use super::*;
use crate::transport::net::contract::{pid, secret};
use crate::transport::net::mem::{MemReplica, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_NET};
use crate::transport::net::{PeerId, Replica, ReplicaEntry};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const HOUR: u64 = 3_600_000_000;

#[tokio::test]
async fn a_bounded_write_is_not_earlier_than_the_bound() {
    // given: a bound one hour ahead
    let r = setup();
    let bound = now_micros() + HOUR;
    // when
    let ensured = ensure_after(r.rep.as_ref(), &admit_of(pid(7)), bound).await;
    let rewritten = rewrite_after(r.rep.as_ref(), &admit_of(pid(8)), bound).await;
    // then
    assert_eq!((ensured.unwrap(), rewritten.unwrap()), (true, true));
    assert!(r.admit_time(pid(7)).await >= bound);
    assert!(r.admit_time(pid(8)).await >= bound);
}

#[tokio::test]
async fn a_bound_from_2100_writes_nothing() {
    let r = setup();
    // when
    let ensured = ensure_after(r.rep.as_ref(), &admit_of(pid(7)), RECORD_TIME_END_MICROS).await;
    let rewritten = rewrite_after(r.rep.as_ref(), &admit_of(pid(8)), RECORD_TIME_END_MICROS).await;
    // then
    assert_eq!((ensured.unwrap(), rewritten.unwrap()), (false, false));
    assert!(r.rep.scan(b"").await.unwrap().is_empty());
}

#[tokio::test]
async fn the_last_countable_bound_is_written() {
    let r = setup();
    let bound = RECORD_TIME_END_MICROS - 1;
    // when
    let written = rewrite_after(r.rep.as_ref(), &admit_of(pid(7)), bound).await;
    // then
    assert!(written.unwrap());
    assert_eq!(r.admit_time(pid(7)).await, bound);
}

#[tokio::test]
async fn a_plain_write_is_by_the_clock_whatever_i_wrote_before() {
    // given: my record under another key, one hour ahead
    let r = setup();
    r.seed(r.me, pid(9), now_micros() + HOUR);
    // when
    ensure(r.rep.as_ref(), &admit_of(pid(7))).await.unwrap();
    rewrite(r.rep.as_ref(), &admit_of(pid(8))).await.unwrap();
    // then
    assert_by_clock(r.admit_time(pid(7)).await);
    assert_by_clock(r.admit_time(pid(8)).await);
}

struct Rig {
    rep: Arc<MemReplica>,
    me: PeerId,
}

fn setup() -> Rig {
    let node = secret(3);
    let ctx = SyncCtx {
        secret: node.clone(),
        network_seed: [9; 32],
        store_dir: None,
    };
    let backend = MemSyncNet::new().backend(ctx);
    Rig {
        rep: backend.replica_mem(REPLICA_NET).unwrap(),
        me: node.peer_id(),
    }
}

impl Rig {
    /// An exclusion record of `subject` by `author` that arrived with this time.
    fn seed(&self, author: PeerId, subject: PeerId, ts_micros: u64) {
        self.rep.put_raw(ReplicaEntry {
            author,
            key: exclude_key(&subject),
            value: encode(&exclude_witness_of(subject)).into(),
            ts_micros,
        });
    }

    async fn admit_time(&self, subject: PeerId) -> u64 {
        self.time(&admit_key(&subject)).await
    }

    async fn time(&self, key: &[u8]) -> u64 {
        let found = self.rep.get(self.me, key).await.unwrap();
        found.expect("no record").ts_micros
    }
}

fn now_micros() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.expect("clock before 1970").as_micros() as u64
}

fn assert_by_clock(ts_micros: u64) {
    let skew = ts_micros.abs_diff(now_micros());
    assert!(skew <= 60_000_000, "{ts_micros} is {skew} us from now");
}
