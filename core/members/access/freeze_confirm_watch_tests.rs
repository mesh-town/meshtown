//! The watcher and the freezes of former admins: which reconciliation it notes, and that a pass
//! writes nothing while an action runs.

use std::time::Instant;

use tokio::sync::broadcast;

use super::*;
use crate::members::access::freeze::FREEZE_PREFIX;
use crate::members::access::freeze_confirm::SETTLE;
use crate::transport::net::{ReplicaEvent, SyncCount};

fn synced(outcome: Result<(), &str>) -> ReplicaEvent {
    let count = |_| SyncCount {
        received: 0,
        sent: 0,
    };
    ReplicaEvent::Synced {
        peer: pid(2),
        outcome: outcome.map(count).map_err(str::to_owned),
    }
}

/// The waits with one node noted, the two replica channels and a timer that fired once.
struct Bus {
    waits: Waits,
    shared: broadcast::Sender<ReplicaEvent>,
    own: broadcast::Sender<ReplicaEvent>,
    shared_rx: broadcast::Receiver<ReplicaEvent>,
    own_rx: broadcast::Receiver<ReplicaEvent>,
    tick: tokio::time::Interval,
}

async fn bus() -> Bus {
    let mut waits = Waits::default();
    waits.add(pid(3), Instant::now());
    let (shared, shared_rx) = broadcast::channel(8);
    let (own, own_rx) = broadcast::channel(8);
    let mut tick = tokio::time::interval(Duration::from_secs(3_600));
    tick.tick().await;
    Bus {
        waits,
        shared,
        own,
        shared_rx,
        own_rx,
        tick,
    }
}

impl Bus {
    async fn wake(&mut self) -> Option<bool> {
        let woke = next_wake(
            &mut self.shared_rx,
            &mut self.own_rx,
            &mut self.tick,
            &mut self.waits,
        );
        assert!(within(woke).await);
        self.waits.state(&pid(3))
    }
}

#[tokio::test]
async fn a_failed_reconciliation_does_not_count() {
    let mut b = bus().await;
    b.shared.send(synced(Err("no route"))).unwrap();
    b.shared.send(ReplicaEvent::LocalChange).unwrap();
    assert_eq!(b.wake().await, Some(false));
}

#[tokio::test]
async fn a_reconciliation_event_in_a_burst_is_not_lost() {
    // alone, before a change
    let mut b = bus().await;
    b.shared.send(synced(Ok(()))).unwrap();
    b.shared.send(ReplicaEvent::LocalChange).unwrap();
    assert_eq!(b.wake().await, Some(true));
    // in the middle of the queue that the debounce drops
    let mut b = bus().await;
    for e in [
        ReplicaEvent::RemoteChange,
        synced(Ok(())),
        ReplicaEvent::RemoteChange,
    ] {
        b.shared.send(e).unwrap();
    }
    drain_both(&mut b.shared_rx, &mut b.own_rx, &mut b.waits);
    assert_eq!(b.waits.state(&pid(3)), Some(true));
}

#[tokio::test]
async fn a_reconciliation_of_the_own_replica_does_not_count() {
    let mut b = bus().await;
    b.own.send(synced(Ok(()))).unwrap();
    b.own.send(ReplicaEvent::LocalChange).unwrap();
    assert_eq!(b.wake().await, Some(false));
    b.own.send(synced(Ok(()))).unwrap();
    drain_both(&mut b.shared_rx, &mut b.own_rx, &mut b.waits);
    assert_eq!(b.waits.state(&pid(3)), Some(false));
}

#[tokio::test]
async fn a_pass_during_an_action_writes_nothing() {
    // given: an administrator that left, and a wait that is over
    let rig = setup();
    let a = pid(2);
    rig.given_admit(rig.me, a);
    rig.given_grant(a);
    rig.given_exclusion(a, a, 100);
    let mut waits = Waits::default();
    let start = Instant::now();
    pass(&rig.access, &mut waits, start).await;
    waits.note_sync(pid(200));
    // when: the pass runs while an action holds the turn
    let turn = rig.access.acting().await;
    rig.given_admit(rig.me, pid(3));
    pass(&rig.access, &mut waits, start + SETTLE).await;
    // then: the list is recomputed, and no freeze is written
    assert_eq!(rig.view().check(pid(3)), Ok(()));
    assert!(rig.shared.scan(FREEZE_PREFIX).await.unwrap().is_empty());
    drop(turn);
    pass(&rig.access, &mut waits, start + SETTLE).await;
    assert!(!rig.shared.scan(FREEZE_PREFIX).await.unwrap().is_empty());
}
