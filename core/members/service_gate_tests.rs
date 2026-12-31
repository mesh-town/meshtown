//! Tests of the service gate of a member (`service_gate.rs`).

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::members::access::tally::{Exclusion, Ledger};
use crate::members::access::view::{Deny, Verdicts};
use crate::transport::net::contract::{pid, secret};
use crate::transport::net::{
    BoxFuture, MemNet, NetStackBuilder, PeerConn, ServiceHandler, EXIT, LOG, PORT, REPLICA,
};

const GATED: [ServiceId; 5] = [SYNC, REPLICA, EXIT, PORT, LOG];

/// Node 1 is me, 2 is excluded, 3 is blocked, 4 is a member, 5 is unknown.
fn view_of(mine: Option<Exclusion>) -> AccessView {
    let me = pid(1);
    let mut excluded: BTreeMap<_, _> = [(pid(2), Exclusion::removed(me, 10))].into();
    excluded.extend(mine.map(|e| (me, e)));
    let view = AccessView::open();
    view.publish(Verdicts {
        me,
        ledger: Arc::new(Ledger {
            admitted: [me, pid(2), pid(3), pid(4)].into_iter().collect(),
            excluded,
            admissions: BTreeMap::new(),
            admins: Default::default(),
            closed: None,
            invited_as: Default::default(),
            standing: Default::default(),
        }),
        blocks: BTreeSet::from([pid(3)]),
    });
    view
}

/// Code and reason of the refusal; `None` — the peer passes.
fn refusal(view: &AccessView, peer: PeerId, svc: ServiceId) -> Option<(u32, &'static [u8])> {
    let gate = gate_of(view.clone());
    gate(peer, svc).err().map(|c| (c.code, c.reason))
}

#[test]
fn excluded_blocked_and_unlisted_are_refused() {
    let view = view_of(None);
    let cases: [(u8, &[u8]); 3] = [(2, b"excluded"), (3, b"refused"), (5, b"not admitted")];
    for (seed, reason) in cases {
        for svc in GATED {
            let got = refusal(&view, pid(seed), svc);
            assert_eq!(got, Some((403, reason)), "node {seed}");
        }
    }
    for svc in GATED {
        assert_eq!(refusal(&view, pid(4), svc), None, "a member must pass");
    }
}

#[test]
fn auth_and_invite_stay_open() {
    let view = view_of(None);
    for seed in [2, 3, 5] {
        assert_eq!(refusal(&view, pid(seed), AUTH), None, "AUTH for {seed}");
        assert_eq!(refusal(&view, pid(seed), INVITE), None, "INVITE for {seed}");
    }
}

#[test]
fn a_node_that_left_keeps_its_service_links() {
    // given: the list says that this node has left
    let view = view_of(Some(Exclusion::left(pid(1), 20)));
    assert_eq!(view.check(pid(4)), Err(Deny::Left));
    // then: the gate still lets the neighbours through
    for svc in GATED {
        assert_eq!(refusal(&view, pid(4), svc), None);
    }
}

#[test]
fn a_node_that_left_still_refuses_the_excluded() {
    let view = view_of(Some(Exclusion::left(pid(1), 20)));
    let cases: [(u8, &[u8]); 3] = [(2, b"excluded"), (3, b"refused"), (5, b"not admitted")];
    for (seed, reason) in cases {
        for svc in GATED {
            let got = refusal(&view, pid(seed), svc);
            assert_eq!(got, Some((403, reason)), "node {seed}");
        }
    }
    for svc in GATED {
        assert_eq!(refusal(&view, pid(4), svc), None, "a member must pass");
    }
}

#[test]
fn a_pending_list_refuses_nobody() {
    let view = AccessView::pending();
    for seed in [2, 5] {
        assert_eq!(refusal(&view, pid(seed), SYNC), None);
    }
}

/// Keeps each accepted connection until the other side closes it.
struct Hold;

impl ServiceHandler for Hold {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        Box::pin(async move { conn.closed().await })
    }
}

fn stack_of(net: &Arc<MemNet>, seed: u8) -> NetStack {
    NetStackBuilder::new(secret(seed))
        .transport(net.transport(&secret(seed)))
        .serve(SYNC, Arc::new(Hold))
        .serve(EXIT, Arc::new(Hold))
        .build()
        .expect("stack")
}

/// Node 1 guards its stack by a list and holds a SYNC and an EXIT connection to node 2.
struct Guarded {
    members: Members,
    sync: Arc<dyn PeerConn>,
    exit: Arc<dyn PeerConn>,
    _stacks: (NetStack, NetStack),
}

async fn guarded() -> Guarded {
    let net = MemNet::new();
    let (mine, other) = (stack_of(&net, 1), stack_of(&net, 2));
    mine.add_hints(other.invite_addrs()[0].clone());
    let members = Members::with_access(AccessView::open());
    members.guard_services(&mine);
    Guarded {
        members,
        sync: mine.connect(pid(2), SYNC).await.expect("SYNC"),
        exit: mine.connect(pid(2), EXIT).await.expect("EXIT"),
        _stacks: (mine, other),
    }
}

/// The verdicts of `view_of`; `back` takes node 2 back.
fn publish(members: &Members, back: bool) {
    let mut verdicts = (*view_of(None).verdicts().expect("published")).clone();
    if back {
        verdicts.ledger = Arc::new(Ledger {
            excluded: BTreeMap::new(),
            ..(*verdicts.ledger).clone()
        });
    }
    members.access().publish(verdicts);
}

#[tokio::test]
async fn a_broadcast_link_of_a_denied_node_closes_after_the_grace() {
    // given: open connections to node 2, which the list then excludes
    let g = guarded().await;
    publish(&g.members, false);
    // when: the services are cut
    g.members.cut_services();
    // then: EXIT closes at once, SYNC still sends and closes after the grace
    assert!(g.exit.is_closed(), "EXIT must close at once");
    assert!(!g.sync.is_closed(), "SYNC must still send the record");
    let closed = tokio::time::timeout(SYNC_GRACE * 5, g.sync.closed()).await;
    assert!(closed.is_ok(), "SYNC stayed open after the grace");
}

#[tokio::test]
async fn a_node_taken_back_during_the_grace_keeps_its_broadcast_link() {
    // given: node 2 was cut and waits for the end of the grace
    let g = guarded().await;
    publish(&g.members, false);
    g.members.cut_services();
    // when: the list takes it back
    publish(&g.members, true);
    // then: its link outlives the grace
    tokio::time::sleep(SYNC_GRACE + SYNC_GRACE / 2).await;
    assert!(!g.sync.is_closed());
}

#[test]
fn cut_services_without_a_stack_closes_nothing() {
    // No runtime here: a delayed cut would panic.
    Members::with_access(view_of(None)).cut_services();
}
