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
async fn a_later_decision_outdates_my_earlier_one_from_a_fast_clock() {
    // given: my exclusion of X written by a clock one hour ahead
    let r = setup();
    let (x, y) = (pid(7), pid(8));
    let excluded = now_micros() + HOUR;
    r.seed(r.me, x, excluded);
    // when: I admit X again
    rewrite(r.rep.as_ref(), &admit_of(x)).await.unwrap();
    // then: the admission is later than the exclusion
    assert!(r.admit_time(x).await > excluded);
    // and the same holds for `ensure`
    ensure(r.rep.as_ref(), &admit_of(y)).await.unwrap();
    assert!(r.admit_time(y).await > excluded);
}

#[tokio::test]
async fn my_record_beyond_the_limit_does_not_move_the_next_one() {
    // given: my record with a time at the limit
    let r = setup();
    r.seed(r.me, pid(7), RECORD_TIME_END_MICROS);
    // when: I write another record
    ensure(r.rep.as_ref(), &admit_of(pid(8))).await.unwrap();
    // then: its time is by the clock
    assert_by_clock(r.admit_time(pid(8)).await);
}

#[tokio::test]
async fn my_record_at_the_last_moment_leaves_the_next_one_countable() {
    // given: my record one microsecond before the limit
    let r = setup();
    r.seed(r.me, pid(7), RECORD_TIME_END_MICROS - 1);
    // when: I write another record
    ensure(r.rep.as_ref(), &admit_of(pid(8))).await.unwrap();
    // then: it is still below the limit
    assert!(r.admit_time(pid(8)).await < RECORD_TIME_END_MICROS);
}

#[tokio::test]
async fn a_foreign_record_does_not_move_mine() {
    // given: a record of another author one hour ahead
    let r = setup();
    r.seed(pid(9), pid(7), now_micros() + HOUR);
    // when: I write a record
    ensure(r.rep.as_ref(), &admit_of(pid(8))).await.unwrap();
    // then: its time is by the clock
    assert_by_clock(r.admit_time(pid(8)).await);
}

#[tokio::test]
async fn every_own_list_record_moves_the_next_one_and_nothing_else_does() {
    let x = pid(7);
    a_rewrite_is_later_than(grant_key(&x), AclKind::Revoke).await;
    a_rewrite_is_later_than(revoke_key(&x), AclKind::Grant).await;
    a_rewrite_is_later_than(admit_key(&x), AclKind::Exclude).await;
    an_admission_is_later_than_my_tombstone().await;
    a_record_outside_the_list_does_not_move_mine().await;
}

/// My record under `earlier_key` is one hour ahead; then I rewrite a record of `kind`.
async fn a_rewrite_is_later_than(earlier_key: Vec<u8>, kind: AclKind) {
    // given
    let r = setup();
    let x = pid(7);
    let earlier = now_micros() + HOUR;
    r.seed_key(earlier_key, encode(&admit_of(x)), earlier);
    // when
    let value = AclValue {
        kind,
        ..admit_of(x)
    };
    rewrite(r.rep.as_ref(), &value).await.unwrap();
    // then
    assert!(r.time(&key_for(kind, &x)).await > earlier, "{kind:?}");
}

async fn an_admission_is_later_than_my_tombstone() {
    // given: my tombstone one hour ahead
    let r = setup();
    let withdrawn = now_micros() + HOUR;
    r.seed_key(exclude_key(&pid(7)), vec![], withdrawn);
    // when
    ensure(r.rep.as_ref(), &admit_of(pid(8))).await.unwrap();
    // then
    assert!(r.admit_time(pid(8)).await > withdrawn);
}

async fn a_record_outside_the_list_does_not_move_mine() {
    // given: my record under a key that is not in the list, one hour ahead
    let r = setup();
    r.seed_key(b"name".to_vec(), b"n".to_vec(), now_micros() + HOUR);
    // when
    ensure(r.rep.as_ref(), &admit_of(pid(8))).await.unwrap();
    // then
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

    /// An own entry that arrived with this time; an empty value is a tombstone.
    fn seed_key(&self, key: Vec<u8>, value: Vec<u8>, ts_micros: u64) {
        self.rep.put_raw(ReplicaEntry {
            author: self.me,
            key,
            value: value.into(),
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
