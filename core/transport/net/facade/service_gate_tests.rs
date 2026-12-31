//! Tests of the service gate (`service_gate.rs`) on `mem`.

use super::{CloseWith, ServiceGate};
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::facade::test_support::{pid, secret, within, Probe, Spy};
use crate::transport::net::facade::{NetStack, NetStackBuilder};
use crate::transport::net::id::PeerId;
use crate::transport::net::mem::conn::MemConn;
use crate::transport::net::mem::MemNet;
use crate::transport::net::service::{ServiceId, AUTH, EXIT};
use crate::transport::net::transport::PeerConn;
use bytes::Bytes;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CODE: u32 = 77;
const REASON: &[u8] = b"gated";

struct Node {
    stack: NetStack,
    spy: Arc<Spy>,
    probe: Arc<Probe>,
}

/// A node with the services `AUTH` and `EXIT`.
fn node(net: &Arc<MemNet>, seed: u8) -> Node {
    let spy = Spy::on(net, &secret(seed)).shared();
    let probe = Probe::new();
    let stack = NetStackBuilder::new(secret(seed))
        .transport(spy.clone())
        .serve(AUTH, probe.clone())
        .serve(EXIT, probe.clone())
        .build()
        .expect("stack");
    Node { stack, spy, probe }
}

/// Two nodes that know the address of each other.
fn pair(net: &Arc<MemNet>) -> (Node, Node) {
    let (a, b) = (node(net, 1), node(net, 2));
    a.stack.add_hints(b.stack.invite_addrs()[0].clone());
    b.stack.add_hints(a.stack.invite_addrs()[0].clone());
    (a, b)
}

/// The refused `(peer, service)` pairs; a test changes them while the gate is in place.
#[derive(Clone, Default)]
struct Denied(Arc<Mutex<Vec<(PeerId, ServiceId)>>>);

impl Denied {
    fn add(&self, seed: u8, svc: ServiceId) {
        self.0.lock().unwrap().push((pid(seed), svc));
    }

    fn gate(&self) -> ServiceGate {
        let list = self.clone();
        Arc::new(move |peer, svc| {
            let hit = list.0.lock().unwrap().contains(&(peer, svc));
            match hit {
                true => Err(CloseWith {
                    code: CODE,
                    reason: REASON,
                }),
                false => Ok(()),
            }
        })
    }
}

async fn dial(from: &Node, seed: u8, svc: ServiceId) -> NetResult<Arc<dyn PeerConn>> {
    within("connect", from.stack.connect(pid(seed), svc)).await
}

fn close_info(conn: &Arc<dyn PeerConn>) -> Option<(u32, Bytes)> {
    let mem = conn.as_any().downcast_ref::<MemConn>();
    mem.expect("a mem connection").close_info()
}

fn gated() -> Option<(u32, Bytes)> {
    Some((CODE, Bytes::from_static(REASON)))
}

#[tokio::test]
async fn refused_dial_does_not_reach_the_transport() {
    let net = MemNet::new();
    let (a, _b) = pair(&net);
    let denied = Denied::default();
    denied.add(2, EXIT);
    a.stack.set_service_gate(denied.gate());

    let res = dial(&a, 2, EXIT).await;

    assert!(matches!(res, Err(NetError::Refused)), "expected Refused");
    assert!(a.spy.connects().is_empty(), "the transport was asked");
    assert!(!a.stack.lets(pid(2), EXIT));
    assert!(a.stack.lets(pid(2), AUTH), "another service stays open");
}

#[tokio::test]
async fn refused_incoming_conn_never_reaches_the_handler() {
    let net = MemNet::new();
    let (a, b) = pair(&net);
    let denied = Denied::default();
    denied.add(1, EXIT);
    b.stack.set_service_gate(denied.gate());

    let conn = dial(&a, 2, EXIT).await.expect("A has no gate");
    within("B closes", conn.closed()).await;

    assert_eq!(close_info(&conn), gated());
    assert_eq!(b.probe.calls(), 0, "the handler was called");
}

#[tokio::test]
async fn close_refused_closes_dialed_and_accepted_conns() {
    let net = MemNet::new();
    let (a, b) = pair(&net);
    let denied = Denied::default();
    a.stack.set_service_gate(denied.gate());
    let dialed = dial(&a, 2, EXIT).await.expect("dial");
    let dialed_far = b.probe.next().await;
    let _from_b = dial(&b, 1, EXIT).await.expect("dial back");
    let accepted = a.probe.next().await;

    denied.add(2, EXIT);

    assert_eq!(a.stack.close_refused(|_, _| true), 2);
    assert_eq!(close_info(&dialed), gated(), "the dialed one");
    assert_eq!(close_info(&accepted), gated(), "the accepted one");
    within("the far end learns", dialed_far.closed()).await;
    assert_eq!(
        a.stack.close_refused(|_, _| true),
        0,
        "a repeat closes nothing"
    );
}

#[tokio::test]
async fn close_refused_leaves_allowed_peers_and_services() {
    let net = MemNet::new();
    let (a, _b) = pair(&net);
    let c = node(&net, 3);
    a.stack.add_hints(c.stack.invite_addrs()[0].clone());
    let denied = Denied::default();
    a.stack.set_service_gate(denied.gate());
    let cut = dial(&a, 2, EXIT).await.expect("dial");
    let other_svc = dial(&a, 2, AUTH).await.expect("dial");
    let other_peer = dial(&a, 3, EXIT).await.expect("dial");

    denied.add(2, EXIT);

    assert_eq!(a.stack.close_refused(|_, _| true), 1);
    assert!(cut.is_closed());
    assert!(!other_svc.is_closed() && !other_peer.is_closed());
}

#[tokio::test]
async fn a_spared_service_stays_open_and_is_reported() {
    let net = MemNet::new();
    let (a, _b) = pair(&net);
    let denied = Denied::default();
    a.stack.set_service_gate(denied.gate());
    let spared = dial(&a, 2, AUTH).await.expect("dial");
    let other = dial(&a, 2, EXIT).await.expect("dial");
    assert!(a.stack.refused_on(AUTH).is_empty(), "nobody is refused yet");

    denied.add(2, EXIT);
    assert!(a.stack.refused_on(AUTH).is_empty(), "only EXIT is refused");
    denied.add(2, AUTH);

    assert_eq!(a.stack.close_refused(|_, svc| svc != AUTH), 1);
    assert!(other.is_closed() && !spared.is_closed());
    assert!(!a.stack.refused_on(AUTH).is_empty());
    assert_eq!(a.stack.close_refused(|_, _| true), 1);
    assert!(
        a.stack.refused_on(AUTH).is_empty(),
        "a closed one is not held"
    );
}

#[tokio::test]
async fn a_conn_refused_during_the_dial_is_closed() {
    let net = MemNet::new();
    let (a, b) = pair(&net);
    // The first question (before the dial) passes, every later one is refused.
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    a.stack.set_service_gate(Arc::new(move |_, _| {
        match count.fetch_add(1, Ordering::SeqCst) {
            0 => Ok(()),
            _ => Err(CloseWith {
                code: CODE,
                reason: REASON,
            }),
        }
    }));

    let res = dial(&a, 2, EXIT).await;

    assert!(matches!(res, Err(NetError::Refused)), "expected Refused");
    assert_eq!(a.spy.connects().len(), 1, "the dial took place");
    let far = b.probe.next().await;
    within("the far end learns", far.closed()).await;
    assert_eq!(close_info(&far), gated());
}

#[tokio::test]
async fn a_change_during_the_question_closes_the_conn() {
    let net = MemNet::new();
    let (a, b) = pair(&net);
    // The second question comes from the check after the dial. During it another thread changes the
    // decision and walks the list, and the question still gets the old answer.
    let asked = AtomicUsize::new(0);
    let refusing = Arc::new(AtomicBool::new(false));
    let walked = Arc::new(AtomicUsize::new(0));
    let (stack, count) = (a.stack.downgrade(), walked.clone());
    a.stack.set_service_gate(Arc::new(move |_, _| {
        if asked.fetch_add(1, Ordering::SeqCst) == 1 {
            refusing.store(true, Ordering::SeqCst);
            let stack = stack.upgrade().expect("the stack is alive");
            let walk = std::thread::spawn(move || stack.close_refused(|_, _| true));
            count.store(walk.join().expect("walk"), Ordering::SeqCst);
            return Ok(());
        }
        match refusing.load(Ordering::SeqCst) {
            true => Err(CloseWith {
                code: CODE,
                reason: REASON,
            }),
            false => Ok(()),
        }
    }));

    let conn = dial(&a, 2, EXIT).await.expect("the question answered Ok");

    assert_eq!(walked.load(Ordering::SeqCst), 1, "the walk missed it");
    assert_eq!(close_info(&conn), gated());
    let far = b.probe.next().await;
    within("the far end learns", far.closed()).await;
}

#[tokio::test]
async fn without_a_gate_everyone_passes() {
    let net = MemNet::new();
    let (a, b) = pair(&net);

    let conn = dial(&a, 2, EXIT).await.expect("dial");

    assert_eq!(b.probe.next().await.peer(), pid(1));
    assert!(a.stack.lets(pid(2), EXIT));
    assert_eq!(a.stack.close_refused(|_, _| true), 0);
    assert!(!conn.is_closed());
}

#[tokio::test]
async fn dropped_conns_are_forgotten() {
    let net = MemNet::new();
    let (a, _b) = pair(&net);
    let tracked = || a.stack.0.gated.live.lock().unwrap().len();
    let first = dial(&a, 2, EXIT).await.expect("dial");
    drop(first);
    let second = dial(&a, 2, EXIT).await.expect("dial");
    assert_eq!(tracked(), 1, "the dropped one stayed");
    second.close(0, b"done");
    let _third = dial(&a, 2, EXIT).await.expect("dial");
    assert_eq!(tracked(), 1, "the closed one stayed");
}

#[tokio::test]
async fn refused_on_names_the_peers_and_the_condition_picks_one() {
    let net = MemNet::new();
    let (a, _b) = pair(&net);
    let c = node(&net, 3);
    a.stack.add_hints(c.stack.invite_addrs()[0].clone());
    let denied = Denied::default();
    a.stack.set_service_gate(denied.gate());
    let second = dial(&a, 2, AUTH).await.expect("dial");
    let third = dial(&a, 3, AUTH).await.expect("dial");

    denied.add(2, AUTH);
    denied.add(3, AUTH);

    let refused = a.stack.refused_on(AUTH);
    assert_eq!(refused, [pid(2), pid(3)].into_iter().collect());
    assert!(a.stack.refused_on(EXIT).is_empty(), "no EXIT connection");
    assert_eq!(a.stack.close_refused(|peer, _| peer == pid(3)), 1);
    assert!(third.is_closed() && !second.is_closed());
    assert_eq!(a.stack.refused_on(AUTH), [pid(2)].into_iter().collect());
}
