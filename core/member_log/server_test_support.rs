//! A rig for the log service: node 2 serves, nodes 1 and 3 ask. The test holds the sending end of each report.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use crate::member_log::access::LogReaders;
use crate::member_log::frame::END_LINE;
use crate::member_log::server::log_service;
use crate::member_log::source::ReportSource;
use crate::members::access::tally::Ledger;
use crate::members::access::view::Verdicts;
use crate::members::membership::Members;
use crate::ports_sharing::types::Audience;
use crate::transport::net::facade::test_support::{pid, secret, within, Probe};
use crate::transport::net::mem::MemNet;
use crate::transport::net::{NetStack, NetStackBuilder, PeerConn, ServiceHandler, StreamPair, LOG};

/// The source of the rig and what the test sees of it.
pub(super) struct Reports {
    pub(super) source: ReportSource,
    calls: Arc<AtomicUsize>,
    started: mpsc::UnboundedReceiver<mpsc::Sender<String>>,
}

impl Reports {
    pub(super) fn new() -> Reports {
        let source = ReportSource::new();
        let calls = Arc::new(AtomicUsize::new(0));
        let (tx, started) = mpsc::unbounded_channel();
        let counted = calls.clone();
        source.set(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            let (parts, rx) = mpsc::channel(4);
            let _ = tx.send(parts);
            Box::pin(async move { Some(rx) })
        }));
        Reports {
            source,
            calls,
            started,
        }
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// The sending end of the report that started.
    pub(super) async fn next(&mut self) -> mpsc::Sender<String> {
        within("a report starts", self.started.recv())
            .await
            .expect("the source is alive")
    }
}

pub(super) struct Rig {
    pub(super) members: Members,
    pub(super) readers: LogReaders,
    conns: [Arc<dyn PeerConn>; 2],
    _keep: (Arc<MemNet>, NetStack, NetStack, NetStack),
}

fn node(net: &Arc<MemNet>, n: u8, handler: Arc<dyn ServiceHandler>) -> NetStack {
    NetStackBuilder::new(secret(n))
        .transport(net.transport(&secret(n)))
        .serve(LOG, handler)
        .build()
        .expect("a node")
}

pub(super) async fn rig(value: Option<Audience>, source: &ReportSource) -> Rig {
    let members = Members::default();
    members.add_verified_conn(pid(1));
    members.add_verified_conn(pid(3));
    let readers = LogReaders::new(value);
    let server = log_service(members.clone(), readers.clone(), source.clone());
    let net = MemNet::new();
    let b = node(&net, 2, server);
    let (a1, a3) = (node(&net, 1, Probe::new()), node(&net, 3, Probe::new()));
    let mut conns = Vec::new();
    for a in [&a1, &a3] {
        a.add_hints(b.invite_addrs()[0].clone());
        let conn = within("A connects to B", a.connect(pid(2), LOG)).await;
        conns.push(conn.expect("connect A to B"));
    }
    Rig {
        members,
        readers,
        conns: conns.try_into().ok().expect("two connections"),
        _keep: (net, a1, a3, b),
    }
}

impl Rig {
    /// Node 1 closes its connection.
    pub(super) fn leave(&self) {
        self.conns[0].close(0, b"gone");
    }

    /// A new stream of node 1 (`who` = 0) or node 3 (`who` = 1), nothing sent yet.
    pub(super) async fn open(&self, who: usize) -> StreamPair {
        within("a stream opens", self.conns[who].open())
            .await
            .expect("stream")
    }

    /// Sends the request and reads the reply.
    pub(super) async fn ask(&self, who: usize) -> (StreamPair, [u8; 2]) {
        let mut pair = self.open(who).await;
        pair.send.write_all(&[1]).await.expect("request");
        let reply = reply(&mut pair).await;
        (pair, reply)
    }

    pub(super) async fn code(&self, who: usize) -> u8 {
        let (_pair, [version, code]) = self.ask(who).await;
        assert_eq!(version, 1);
        code
    }

    /// The verdicts of node 2: 1 and 3 are members, `blocked` are blocked by the owner.
    pub(super) fn block(&self, blocked: &[u8]) {
        let ledger = Ledger {
            admitted: [pid(1), pid(3)].into_iter().collect(),
            excluded: BTreeMap::new(),
            admissions: BTreeMap::new(),
            admins: BTreeSet::new(),
            closed: None,
            invited_as: BTreeMap::new(),
            standing: Default::default(),
        };
        self.members.access().publish(Verdicts {
            me: pid(2),
            ledger: Arc::new(ledger),
            blocks: blocked.iter().map(|n| pid(*n)).collect(),
        });
    }
}

pub(super) async fn reply(pair: &mut StreamPair) -> [u8; 2] {
    let mut reply = [0u8; 2];
    within("reply", pair.recv.read_exact(&mut reply))
        .await
        .expect("a reply");
    reply
}

/// Everything up to the end of the stream; a reset counts as an end.
pub(super) async fn rest(pair: &mut StreamPair) -> String {
    let mut text = Vec::new();
    let _ = within("the stream ends", pair.recv.read_to_end(&mut text)).await;
    String::from_utf8(text).expect("text")
}

/// A transfer to node 1 that has started: the reader holds the first part.
pub(super) async fn started(
    rig: &Rig,
    reports: &mut Reports,
) -> (StreamPair, mpsc::Sender<String>) {
    let (mut pair, answer) = rig.ask(0).await;
    assert_eq!(answer, [1, 0]);
    let parts = reports.next().await;
    parts.send("part one\n".to_string()).await.expect("part");
    let mut first = [0u8; 9];
    within("the first part", pair.recv.read_exact(&mut first))
        .await
        .expect("the first part");
    assert_eq!(&first, b"part one\n");
    (pair, parts)
}

/// Sends the last line and checks that the reader gets exactly it.
pub(super) async fn finish(mut pair: StreamPair, parts: mpsc::Sender<String>) {
    let end = format!("{END_LINE}\n");
    parts.send(end.clone()).await.expect("the last line");
    drop(parts);
    assert_eq!(rest(&mut pair).await, end);
}
