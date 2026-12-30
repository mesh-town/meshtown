//! A member that answers by a script, and the reader over `MemNet`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use super::*;
use crate::transport::net::facade::test_support::{pid, secret, within};
use crate::transport::net::mem::MemNet;
use crate::transport::net::{BoxFuture, NetStackBuilder, ServiceHandler};

#[path = "dial_access_tests.rs"]
mod access;

const SOON: Duration = Duration::from_millis(200);
const LONG: Duration = Duration::from_secs(20);

#[derive(Clone)]
struct Script {
    reply: Vec<u8>,
    text: Vec<u8>,
    /// The member ends its stream after the text.
    finish: bool,
}

fn script(reply: &[u8], text: &[u8], finish: bool) -> Script {
    Script {
        reply: reply.to_vec(),
        text: text.to_vec(),
        finish,
    }
}

struct Scripted {
    script: Script,
    calls: Arc<AtomicUsize>,
    closed: mpsc::UnboundedSender<()>,
}

impl ServiceHandler for Scripted {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let (script, closed) = (self.script.clone(), self.closed.clone());
        Box::pin(async move {
            let mut pair = conn.accept().await.expect("a stream");
            let _ = pair.recv.read_u8().await;
            let _ = pair.send.write_all(&script.reply).await;
            let _ = pair.send.write_all(&script.text).await;
            if script.finish {
                let _ = pair.send.shutdown().await;
            }
            while conn.accept().await.is_ok() {}
            let _ = closed.send(());
        })
    }
}

struct Rig {
    reader: NetStack,
    members: Members,
    calls: Arc<AtomicUsize>,
    closed: mpsc::UnboundedReceiver<()>,
    _keep: (Arc<MemNet>, NetStack),
}

fn rig(served: Option<Script>) -> Rig {
    let net = MemNet::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let (tx, closed) = mpsc::unbounded_channel();
    let mut builder = NetStackBuilder::new(secret(2)).transport(net.transport(&secret(2)));
    if let Some(script) = served {
        let calls = calls.clone();
        builder = builder.serve(
            LOG,
            Arc::new(Scripted {
                script,
                calls,
                closed: tx,
            }),
        );
    }
    let server = builder.build().expect("the member");
    let reader = NetStackBuilder::new(secret(1))
        .transport(net.transport(&secret(1)))
        .build()
        .expect("the reader");
    reader.add_hints(server.invite_addrs()[0].clone());
    let members = Members::default();
    members.add_verified_conn(pid(2));
    Rig {
        reader,
        members,
        calls,
        closed,
        _keep: (net, server),
    }
}

impl Rig {
    async fn read(&self, limits: Limits) -> Result<mpsc::Receiver<Bytes>, LogDialError> {
        let read = read_within(&self.reader, &self.members, pid(2), limits);
        within("an answer", read).await
    }

    async fn closed(&mut self) {
        within("the connection closes", self.closed.recv())
            .await
            .expect("the member is alive");
    }
}

fn limits() -> Limits {
    Limits {
        deadline: LONG,
        idle: LONG,
        max_bytes: MAX_BYTES,
    }
}

async fn all(mut rx: mpsc::Receiver<Bytes>) -> Vec<u8> {
    let mut text = Vec::new();
    while let Some(part) = within("a part or the end", rx.recv()).await {
        text.extend_from_slice(&part);
    }
    text
}

#[tokio::test]
async fn a_member_log_arrives_whole() {
    let text = "line\n".repeat(60_000);
    let mut rig = rig(Some(script(&[1, 0], text.as_bytes(), true)));
    let rx = rig.read(limits()).await.expect("a log");
    assert_eq!(all(rx).await, text.as_bytes());
    rig.closed().await;
}

#[tokio::test]
async fn each_code_gives_its_error() {
    let cases = [
        (1, LogDialError::Closed),
        (3, LogDialError::Empty),
        (7, LogDialError::Busy),
        (
            6,
            LogDialError::Failed("the member answered code 6".to_string()),
        ),
        (
            99,
            LogDialError::Failed("the member answered code 99".to_string()),
        ),
    ];
    for (code, error) in cases {
        let mut rig = rig(Some(script(&[1, code], b"", true)));
        assert_eq!(rig.read(limits()).await.err(), Some(error), "code {code}");
        rig.closed().await;
    }
}

#[tokio::test]
async fn a_foreign_reply_version_is_failed() {
    let mut rig = rig(Some(script(&[2, 0], b"text", true)));
    let error = LogDialError::Failed("unknown reply version 2".to_string());
    assert_eq!(rig.read(limits()).await.err(), Some(error));
    rig.closed().await;
}

#[tokio::test]
async fn a_node_without_the_service_is_unsupported() {
    let rig = rig(None);
    let got = rig.read(limits()).await.err();
    assert_eq!(got, Some(LogDialError::Unsupported));
}

#[tokio::test]
async fn an_offline_member_is_refused_without_a_dial() {
    let mut rig = rig(Some(script(&[1, 0], b"", true)));
    rig.members = Members::default();
    let got = rig.read(limits()).await.err();
    assert_eq!(got, Some(LogDialError::Offline));
    assert_eq!(rig.calls.load(Ordering::SeqCst), 0, "connections");
}

#[tokio::test]
async fn a_silent_member_is_offline_after_the_deadline() {
    let mut rig = rig(Some(script(b"", b"", false)));
    let read = read_member_log(&rig.reader, &rig.members, pid(2), SOON);
    let got = within("the deadline", read).await.err();
    assert_eq!(got, Some(LogDialError::Offline));
    rig.closed().await;
}

#[test]
fn each_connect_error_has_its_meaning() {
    let no_path = |answered| NetError::NoPath {
        text: "no path".to_string(),
        answered,
    };
    let cases = [
        (no_path(false), LogDialError::Offline),
        (no_path(true), LogDialError::Failed("no path".to_string())),
        (
            NetError::Other(anyhow::anyhow!("no slot")),
            LogDialError::Failed("no slot".to_string()),
        ),
        (NetError::NoRoute, LogDialError::Offline),
        (NetError::Timeout, LogDialError::Offline),
        (NetError::Refused, LogDialError::Unsupported),
        (
            NetError::Closed,
            LogDialError::Failed(NetError::Closed.to_string()),
        ),
    ];
    for (from, to) in cases {
        assert_eq!(connect_error(from), to);
    }
}

#[test]
fn a_failure_text_has_no_control_characters() {
    let text = LogDialError::Failed("a[2Jb".to_string());
    assert_eq!(failed("a\x1b[2Jb"), text);
}

#[tokio::test]
async fn a_connect_that_hangs_is_offline_after_the_deadline() {
    let rig = rig(Some(script(&[1, 0], b"", true)));
    // Every packet takes longer than the test waits, so the connection never completes.
    rig._keep.0.set_delay(LONG);
    let read = read_member_log(&rig.reader, &rig.members, pid(2), SOON);
    let got = within("the deadline", read).await.err();
    assert_eq!(got, Some(LogDialError::Offline));
    assert_eq!(rig.calls.load(Ordering::SeqCst), 0, "connections");
}

#[tokio::test]
async fn the_stream_stops_at_the_limit() {
    let mut rig = rig(Some(script(&[1, 0], &[b'x'; 25], true)));
    let limits = Limits {
        max_bytes: 10,
        ..limits()
    };
    let rx = rig.read(limits).await.expect("a log");
    assert_eq!(all(rx).await, b"xxxxxxxxxx");
    rig.closed().await;
}

#[tokio::test]
async fn a_stalled_stream_ends() {
    let mut rig = rig(Some(script(&[1, 0], b"part", false)));
    let limits = Limits {
        idle: SOON,
        ..limits()
    };
    let rx = rig.read(limits).await.expect("a log");
    assert_eq!(all(rx).await, b"part");
    rig.closed().await;
}

#[tokio::test]
async fn a_closed_receiver_closes_the_connection() {
    let mut rig = rig(Some(script(&[1, 0], b"part", false)));
    let mut rx = rig.read(limits()).await.expect("a log");
    let part = within("the first part", rx.recv()).await;
    assert_eq!(part.as_deref(), Some(&b"part"[..]));
    drop(rx);
    rig.closed().await;
}

#[test]
fn the_working_limits_are_the_constants() {
    let limits = Limits::working(REPLY_DEADLINE);
    assert_eq!(limits.deadline, Duration::from_secs(30));
    assert_eq!(limits.idle, Duration::from_secs(30));
    assert_eq!(limits.max_bytes, 64 * 1024 * 1024);
    assert_eq!(Limits::working(SOON).deadline, SOON);
}
