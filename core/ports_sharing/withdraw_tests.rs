//! Closing the access cuts open streams: two nodes over `MemNet`, node B shares devices, members ask for them.
//! A device address is private and unreachable here, so the connection address is mapped to loopback.

use std::net::{SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use super::{until_withdrawn, Changes};
use crate::members::membership::Members;
use crate::ports_sharing::server::PortServer;
use crate::ports_sharing::test_support::{datagram_frame, node, spawn_udp_echo, tcp_echo};
use crate::ports_sharing::udp::MAX_UDP_SESSIONS_SERVED;
use crate::ports_sharing::{
    encode_port_request, Audience, PortRequest, Proto, Published, PublishedPortsTable,
    SharedDevice, PORT_CODE_OK, PORT_FRAME_VERSION,
};
use crate::transport::net::facade::test_support::{pid, within, Probe};
use crate::transport::net::{MemNet, NetStack, ServiceHandler, StreamPair, PORT};

pub(super) fn to_loopback(addr: SocketAddr) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], addr.port()))
}

pub(super) fn private(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new([10, 77, 88, 99].into(), port)
}

pub(super) fn device(
    proto: Proto,
    shown: u16,
    name: &str,
    port: u16,
    audience: Audience,
) -> SharedDevice {
    SharedDevice {
        port: shown,
        proto,
        name: name.into(),
        audience,
        address: private(port),
    }
}

/// Node B (seed 2) with members 1 and 3; nodes A1 and A3 each hold one open stream to it.
pub(super) struct Rig {
    pub(super) table: PublishedPortsTable,
    pub(super) members: Members,
    pub(super) udp_sessions: Arc<Semaphore>,
    _keep: (Arc<MemNet>, NetStack, NetStack, NetStack),
    pub(super) pairs: Vec<StreamPair>,
}

pub(super) async fn rig(
    table: PublishedPortsTable,
    remap: crate::ports_sharing::target::Remap,
) -> Rig {
    let members = Members::default();
    members.add_verified_conn(pid(1));
    members.add_verified_conn(pid(3));
    let udp_sessions = Arc::new(Semaphore::new(MAX_UDP_SESSIONS_SERVED));
    let server: Arc<dyn ServiceHandler> = Arc::new(PortServer {
        members: members.clone(),
        table: table.clone(),
        udp_sessions: udp_sessions.clone(),
        udp_lines: Arc::default(),
        traffic: Default::default(),
        dial_at: remap,
        ..PortServer::base(
            Members::default(),
            PublishedPortsTable::new(vec![]),
            Default::default(),
        )
    });
    let net = MemNet::new();
    let b = node(&net, 2, server);
    let (a1, a3) = (node(&net, 1, Probe::new()), node(&net, 3, Probe::new()));
    let mut pairs = Vec::new();
    for a in [&a1, &a3] {
        a.add_hints(b.invite_addrs()[0].clone());
        let conn = within("A connects to B", a.connect(pid(2), PORT))
            .await
            .expect("connect A to B");
        pairs.push(
            within("A opens a stream", conn.open())
                .await
                .expect("stream"),
        );
    }
    Rig {
        table,
        members,
        udp_sessions,
        _keep: (net, a1, a3, b),
        pairs,
    }
}

pub(super) async fn open(pair: &mut StreamPair, proto: Proto, port: u16) {
    let frame = encode_port_request(PortRequest { proto, port });
    pair.send.write_all(&frame).await.unwrap();
    let mut reply = [0u8; 2];
    within("reply", pair.recv.read_exact(&mut reply))
        .await
        .unwrap();
    assert_eq!(reply, [PORT_FRAME_VERSION, PORT_CODE_OK]);
}

/// Sends `bytes` and waits for the same bytes back.
pub(super) async fn echo(pair: &mut StreamPair, bytes: &[u8]) {
    pair.send.write_all(bytes).await.unwrap();
    let mut back = vec![0u8; bytes.len()];
    within("echo", pair.recv.read_exact(&mut back))
        .await
        .unwrap();
    assert_eq!(back, bytes);
}

/// The guest side after the cut: reading ends (no data). Returns how it ends.
pub(super) async fn guest_sees_end(pair: &mut StreamPair) -> String {
    let mut buf = [0u8; 16];
    match within("the stream ends", pair.recv.read(&mut buf)).await {
        Ok(0) => "end of stream".into(),
        Ok(n) => panic!("data after the cut: {n} bytes"),
        Err(e) => format!("error: {e}"),
    }
}

pub(super) async fn eventually(what: &str, mut ok: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !ok() {
        assert!(Instant::now() < until, "not reached: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A TCP device whose address maps to `listener`.
pub(super) async fn tcp_table(
    name: &str,
    audience: Audience,
) -> (PublishedPortsTable, TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let row = device(Proto::Tcp, 8080, name, port, audience);
    (
        PublishedPortsTable::with_devices(vec![], vec![row]),
        listener,
        port,
    )
}

#[tokio::test]
async fn stop_sharing_cuts_open_tcp_stream() {
    // given: A1 uses a TCP device; the device holds the connection
    let (table, listener, _) = tcp_table("camera", Audience::All).await;
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    let (mut target, _) = within("the device accepts", listener.accept())
        .await
        .unwrap();
    // when: the owner stops sharing
    rig.table.set_devices(vec![]);
    // then: the guest sees the end and the device connection is closed
    let seen = guest_sees_end(&mut rig.pairs[0]).await;
    eprintln!("guest TCP sees: {seen}");
    let mut buf = [0u8; 4];
    let read = within("device end", target.read(&mut buf)).await;
    assert!(matches!(read, Ok(0) | Err(_)), "device still gets data");
}

#[tokio::test]
async fn stop_sharing_cuts_open_udp_session() {
    // given: A1 uses a UDP device, a session slot is taken
    let echo_port = spawn_udp_echo().await;
    let row = device(Proto::Udp, 5000, "sensor", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row]);
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Udp, 5000).await;
    echo(&mut rig.pairs[0], &datagram_frame(b"ping")).await;
    assert_eq!(
        rig.udp_sessions.available_permits(),
        MAX_UDP_SESSIONS_SERVED - 1
    );
    // when: the owner stops sharing
    rig.table.set_devices(vec![]);
    // then: the guest sees the end and the slot is free
    let seen = guest_sees_end(&mut rig.pairs[0]).await;
    eprintln!("guest UDP sees: {seen}");
    let slots = rig.udp_sessions.clone();
    eventually("slot is free", || {
        slots.available_permits() == MAX_UDP_SESSIONS_SERVED
    })
    .await;
}

#[tokio::test]
async fn member_removed_from_audience_is_cut_and_others_stay() {
    // given: both members use the same device
    let echo_port = tcp_echo().await;
    let row = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row.clone()]);
    let mut rig = rig(table, to_loopback).await;
    for pair in rig.pairs.iter_mut() {
        open(pair, Proto::Tcp, 8080).await;
        echo(pair, b"hi").await;
    }
    // when: the owner leaves only the second member in the audience
    let audience = Audience::Nodes(vec![pid(3)]);
    rig.table
        .set_devices(vec![SharedDevice { audience, ..row }]);
    // then: the first is cut, the second goes on
    guest_sees_end(&mut rig.pairs[0]).await;
    echo(&mut rig.pairs[1], b"still here").await;
}

#[tokio::test]
async fn new_device_address_cuts_the_old_stream() {
    // given: a stream to a device
    let echo_port = tcp_echo().await;
    let row = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row.clone()]);
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    echo(&mut rig.pairs[0], b"hi").await;
    // when: the same row now leads to another address
    let moved = SharedDevice {
        address: private(echo_port + 1),
        ..row
    };
    rig.table.set_devices(vec![moved]);
    // then: the old stream ends
    guest_sees_end(&mut rig.pairs[0]).await;
}

/// Changes the table while a stream is open, then checks the stream still works.
async fn stream_survives(change: impl FnOnce(&PublishedPortsTable, SharedDevice)) {
    let echo_port = tcp_echo().await;
    let row = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row.clone()]);
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    echo(&mut rig.pairs[0], b"hi").await;
    change(&rig.table, row);
    // a cut needs only a poll of the server task; this pause is far longer than that
    tokio::time::sleep(Duration::from_millis(300)).await;
    echo(&mut rig.pairs[0], b"still here").await;
}

#[tokio::test]
async fn rename_keeps_the_stream() {
    stream_survives(|table, row| {
        table.set_devices(vec![SharedDevice {
            name: "door".into(),
            ..row
        }]);
    })
    .await;
}

#[tokio::test]
async fn change_of_other_port_keeps_the_stream() {
    stream_survives(|table, row| {
        let other = device(Proto::Tcp, 9090, "printer", 1, Audience::All);
        table.set_devices(vec![row, other]);
        table.set_published(vec![]);
    })
    .await;
}

#[tokio::test]
async fn withdrawal_during_connect_is_not_lost() {
    // given: the table is read and the owner closes the access before the work is started
    let table = PublishedPortsTable::with_devices(
        vec![],
        vec![device(Proto::Tcp, 8080, "camera", 1, Audience::All)],
    );
    let members = Members::default();
    let (mut changes, share) = Changes::subscribe(&members, &table, (Proto::Tcp, 8080));
    assert!(share.is_some());
    table.set_devices(vec![]);
    // when: the work (a connect that never ends) runs now
    let check = || table.share_of(Proto::Tcp, 8080).is_some();
    let done = until_withdrawn(&mut changes, check, std::future::pending::<()>());
    // then: the change made after the read is seen, the work is dropped
    assert_eq!(within("the wait ends", done).await, None);
}

#[tokio::test]
async fn clear_published_cuts_streams() {
    // given: one stream to an own port, one to a device
    let (own, echo_port) = (tcp_echo().await, tcp_echo().await);
    let port_row = Published {
        proto: Proto::Tcp,
        port: own,
        name: "web".into(),
        audience: Audience::All,
    };
    let dev = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![port_row], vec![dev]);
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    echo(&mut rig.pairs[0], b"hi").await;
    open(&mut rig.pairs[1], Proto::Tcp, own).await;
    // when: the network changes and both lists are cleared
    rig.table.set_published(vec![]);
    rig.table.set_devices(vec![]);
    // then: both streams end
    guest_sees_end(&mut rig.pairs[0]).await;
    guest_sees_end(&mut rig.pairs[1]).await;
}
