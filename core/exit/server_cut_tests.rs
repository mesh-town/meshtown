//! An exit connection of a member the list stops letting in is cut with all its streams (`cut.rs`).

use super::*;
use crate::exit::udpgw::{UDPGW_HOST, UDPGW_PORT};
use crate::members::access::tally::{Exclusion, Ledger};
use crate::members::access::view::{AccessView, Deny, Verdicts, ACCESS_CLOSE_CODE};
use crate::transport::net::facade::test_support::{pid, within};
use crate::transport::net::{LinkInfo, NetResult, StreamPair};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicUsize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;

use super::service_fixture::*;

/// The list of node 2: members 1 and 3 are listed, `blocked` are blocked by the owner.
fn verdicts(blocked: &[PeerId]) -> Verdicts {
    let ledger = Ledger {
        admitted: [pid(1), pid(3)].into_iter().collect(),
        excluded: BTreeMap::new(),
        admissions: BTreeMap::new(),
        admins: BTreeSet::new(),
        closed: None,
        invited_as: BTreeMap::new(),
        standing: Default::default(),
    };
    Verdicts {
        me: pid(2),
        ledger: Arc::new(ledger),
        blocks: blocked.iter().copied().collect(),
    }
}

/// The same list after member 3 excluded member 1.
fn member_1_excluded() -> Verdicts {
    let mut all = verdicts(&[]);
    Arc::make_mut(&mut all.ledger)
        .excluded
        .insert(pid(1), Exclusion::removed(pid(3), 0));
    all
}

/// Opens a stream to the echo site on `conn` and waits for the `EXIT_CODE_OK` reply.
async fn open_echo(conn: &Arc<dyn PeerConn>) -> StreamPair {
    let mut pair = within("open", conn.open()).await.expect("stream opened");
    pair.send
        .write_all(&request("site.test", 80))
        .await
        .expect("frame sent");
    let reply = read_reply(&mut pair.recv).await;
    assert_eq!(reply, [EXIT_PROTOCOL_VERSION, EXIT_CODE_OK]);
    pair
}

/// Sends `data` and reads the same bytes back.
async fn echo(pair: &mut StreamPair, data: &[u8]) {
    pair.send.write_all(data).await.expect("data sent");
    let mut back = vec![0u8; data.len()];
    within("echo", pair.recv.read_exact(&mut back))
        .await
        .expect("echo came back");
    assert_eq!(back, data);
}

/// The stream must end (end of stream or an error), without data.
async fn sees_end(pair: &mut StreamPair) {
    let mut buf = [0u8; 16];
    match within("the stream ends", pair.recv.read(&mut buf)).await {
        Ok(0) | Err(_) => {}
        Ok(n) => panic!("data after the cut: {n} bytes"),
    }
}

async fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !ok() {
        assert!(Instant::now() < until, "not reached: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn echo_site() -> Opts {
    Opts {
        site: Site::Echo,
        limits: ExitLimits::fixed(10),
        ..Opts::default()
    }
}

#[tokio::test]
async fn excluded_member_loses_open_exit_streams() {
    // given: two members exchange data with the echo site
    let fx = setup(echo_site()).await;
    let (conn3, _stack3) = fx.second_member(3).await;
    let mut first = open_echo(&fx.conn).await;
    let mut second = open_echo(&conn3).await;
    echo(&mut first, b"one").await;
    echo(&mut second, b"two").await;
    assert_eq!(fx.cfg.limits.live(), 2, "both places are taken");
    // when: the list blocks the first member
    fx.cfg.members.access().publish(verdicts(&[pid(1)]));
    // then: the stream of the first ends, its handler ends, its place is free; the second goes on
    sees_end(&mut first).await;
    within("handler ends", fx.handle_ended()).await;
    wait_for("one place is free", || fx.cfg.limits.live() == 1).await;
    echo(&mut second, b"still here").await;
}

#[tokio::test]
async fn excluded_member_loses_the_udp_gateway() {
    // given: the member holds an open gateway stream
    let fx = setup(echo_site()).await;
    let mut pair = within("open", fx.conn.open()).await.expect("stream opened");
    pair.send
        .write_all(&request(UDPGW_HOST, UDPGW_PORT))
        .await
        .expect("frame sent");
    let reply = read_reply(&mut pair.recv).await;
    assert_eq!(reply, [EXIT_PROTOCOL_VERSION, EXIT_CODE_OK]);
    // when: the list blocks the member
    fx.cfg.members.access().publish(verdicts(&[pid(1)]));
    // then: the gateway stream ends
    sees_end(&mut pair).await;
}

#[tokio::test]
async fn excluded_member_is_refused_after_reconnect() {
    // given: a member that was cut
    let fx = setup(echo_site()).await;
    let (conn3, stack3) = fx.second_member(3).await;
    let mut old = open_echo(&conn3).await;
    fx.cfg.members.access().publish(verdicts(&[pid(3)]));
    sees_end(&mut old).await;
    drop(stack3);
    // when: it connects again and opens a stream
    let (conn3, _stack3) = fx.second_member(3).await;
    let mut pair = within("open", conn3.open()).await.expect("stream opened");
    pair.send
        .write_all(&request("site.test", 80))
        .await
        .expect("frame sent");
    // then: the exit refuses at once
    let reply = read_reply(&mut pair.recv).await;
    assert_eq!(reply, [EXIT_PROTOCOL_VERSION, EXIT_CODE_REFUSED]);
}

#[tokio::test]
async fn lost_member_link_keeps_exit_streams() {
    // given: a working stream, the list allows the member
    let fx = setup(echo_site()).await;
    fx.cfg.members.access().publish(verdicts(&[]));
    let mut pair = open_echo(&fx.conn).await;
    echo(&mut pair, b"hi").await;
    // when: the link of the member drops for a moment and the list is published again
    fx.cfg.members.remove_verified_conn(pid(1));
    fx.cfg.members.access().publish(verdicts(&[]));
    // then: the stream goes on
    echo(&mut pair, b"still here").await;
}

#[tokio::test]
async fn exclusion_after_a_harmless_publication_cuts() {
    // given: a harmless publication came and the data goes both ways
    let fx = setup(echo_site()).await;
    let mut pair = open_echo(&fx.conn).await;
    fx.cfg.members.access().publish(verdicts(&[]));
    echo(&mut pair, b"hi").await;
    // when: the list blocks the member
    fx.cfg.members.access().publish(verdicts(&[pid(1)]));
    // then: the stream ends
    sees_end(&mut pair).await;
}

#[tokio::test]
async fn cut_closes_the_whole_connection() {
    // given: a member with an open stream
    let fx = setup(echo_site()).await;
    let mut pair = open_echo(&fx.conn).await;
    echo(&mut pair, b"hi").await;
    // when: the list blocks the member
    fx.cfg.members.access().publish(verdicts(&[pid(1)]));
    // then: the connection closes, so a new stream cannot wait for an answer
    within("connection closes", fx.conn.closed()).await;
    assert!(fx.conn.is_closed(), "connection stays open");
}

/// A connection of member 1 whose first `accept` excludes the member and then gives a stream at once.
/// The next `accept` never ends. `close` is recorded.
struct ExcludedWhileAccepting {
    access: AccessView,
    accepts: AtomicUsize,
    closes: Mutex<Vec<(u32, Vec<u8>)>>,
}

impl ExcludedWhileAccepting {
    fn new(access: AccessView) -> Arc<Self> {
        Arc::new(Self {
            access,
            accepts: AtomicUsize::new(0),
            closes: Mutex::new(Vec::new()),
        })
    }

    fn closes(&self) -> Vec<(u32, Vec<u8>)> {
        self.closes.lock().expect("closes lock").clone()
    }
}

impl PeerConn for ExcludedWhileAccepting {
    fn peer(&self) -> PeerId {
        pid(1)
    }

    fn stable_id(&self) -> u64 {
        1
    }

    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(std::future::pending())
    }

    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(async {
            if self.accepts.fetch_add(1, Ordering::SeqCst) > 0 {
                return std::future::pending().await;
            }
            self.access.publish(member_1_excluded());
            Ok(StreamPair {
                send: Box::new(tokio::io::sink()),
                recv: Box::new(tokio::io::empty()),
            })
        })
    }

    fn link(&self) -> LinkInfo {
        LinkInfo::default()
    }

    fn close(&self, code: u32, reason: &[u8]) {
        let mut closes = self.closes.lock().expect("closes lock");
        closes.push((code, reason.to_vec()));
    }

    fn closed(&self) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }

    fn is_closed(&self) -> bool {
        !self.closes().is_empty()
    }
}

#[tokio::test]
async fn denial_published_while_a_stream_is_accepted_cuts() {
    // given: a connection on which the denial comes together with a stream, before the next wait
    let fx = setup(echo_site()).await;
    let conn = ExcludedWhileAccepting::new(fx.cfg.members.access());
    // when: the exit serves the connection
    let served = exit_service(fx.cfg.clone()).handle(conn.clone());
    // then: the denial is not lost; the connection closes once, with the reason of the denial
    within("handler ends", served).await;
    let reason = Deny::Excluded.wire_reason().to_vec();
    assert_eq!(conn.closes(), vec![(ACCESS_CLOSE_CODE, reason)]);
}
