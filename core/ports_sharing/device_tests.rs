//! Two nodes over `MemNet`: node B shares devices, node A (a member) asks for them. A device address is
//! private and unreachable here, so the connection address is mapped to loopback just before it opens
//! (the port of the device address is the loopback port); the address check still runs on the real address.

use std::net::{SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};
use tokio::time::timeout;

use crate::members::membership::Members;
use crate::ports_sharing::server::port_service_dialing;
use crate::ports_sharing::test_support::{datagram_frame, node, spawn_udp_echo, tcp_echo};
use crate::ports_sharing::{
    encode_port_request, port_service, Audience, PortRequest, Proto, PublishedPortsTable,
    SharedDevice, PORT_CODE_CONNECT_FAILED, PORT_CODE_OK, PORT_CODE_REFUSED, PORT_FRAME_VERSION,
};
use crate::transport::net::facade::test_support::{pid, within, Probe};
use crate::transport::net::{MemNet, NetStack, ServiceHandler, StreamPair, PORT};

/// The device address keeps its port, the host becomes loopback.
fn to_loopback(addr: SocketAddr) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], addr.port()))
}

fn device(proto: Proto, shown: u16, address: SocketAddrV4, audience: Audience) -> SharedDevice {
    SharedDevice {
        port: shown,
        proto,
        name: "camera".into(),
        audience,
        address,
    }
}

fn private(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new([10, 77, 88, 99].into(), port)
}

/// A (member) opens a stream to B, which serves `handler`.
async fn ask(handler: Arc<dyn ServiceHandler>) -> (StreamPair, (Arc<MemNet>, NetStack, NetStack)) {
    let net = MemNet::new();
    let (a, b) = (node(&net, 1, Probe::new()), node(&net, 2, handler));
    a.add_hints(b.invite_addrs()[0].clone());
    let conn = within("A connects to B", a.connect(pid(2), PORT))
        .await
        .expect("connect A to B");
    let pair = within("A opens a stream", conn.open())
        .await
        .expect("stream is open");
    (pair, (net, a, b))
}

fn members() -> Members {
    let members = Members::default();
    members.add_verified_conn(pid(1));
    members
}

async fn request(pair: &mut StreamPair, proto: Proto, port: u16) {
    let frame = encode_port_request(PortRequest { proto, port });
    pair.send.write_all(&frame).await.unwrap();
}

async fn hear(pair: &mut StreamPair, n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    within("A hears B", pair.recv.read_exact(&mut buf))
        .await
        .expect("read from the stream");
    buf
}

/// Nobody connected to the listener: a connection would wait in the kernel queue.
async fn nobody_connected(listener: &TcpListener) -> bool {
    timeout(Duration::from_millis(100), listener.accept())
        .await
        .is_err()
}

#[tokio::test]
async fn device_tcp_and_udp_reach_the_device() {
    // given: a TCP echo and a UDP echo play the devices
    let (tcp, udp) = (tcp_echo().await, spawn_udp_echo().await);
    let table = PublishedPortsTable::with_devices(
        vec![],
        vec![
            device(Proto::Tcp, 8080, private(tcp), Audience::All),
            device(Proto::Udp, 5000, private(udp), Audience::All),
        ],
    );
    let (mut pair, _keep) = ask(port_service_dialing(members(), table, to_loopback)).await;

    // when: A asks for the TCP device
    request(&mut pair, Proto::Tcp, 8080).await;
    // then: the reply is OK and bytes come back from the device
    assert_eq!(hear(&mut pair, 2).await, [PORT_FRAME_VERSION, PORT_CODE_OK]);
    pair.send.write_all(b"hello device").await.unwrap();
    assert_eq!(hear(&mut pair, 12).await, b"hello device");

    // when: A asks for the UDP device on another stream
    let (mut pair, _keep) = ask(port_service_dialing(
        members(),
        PublishedPortsTable::with_devices(
            vec![],
            vec![device(Proto::Udp, 5000, private(udp), Audience::All)],
        ),
        to_loopback,
    ))
    .await;
    request(&mut pair, Proto::Udp, 5000).await;
    assert_eq!(hear(&mut pair, 2).await, [PORT_FRAME_VERSION, PORT_CODE_OK]);
    // then: a datagram frame goes to the device and its echo comes back
    pair.send.write_all(&datagram_frame(b"ping")).await.unwrap();
    assert_eq!(hear(&mut pair, 8).await, datagram_frame(b"ping"));
}

#[tokio::test]
async fn device_outside_audience_is_refused() {
    // given: the device is shared with another node only
    let (listener, port) = listener().await;
    let table = PublishedPortsTable::with_devices(
        vec![],
        vec![device(
            Proto::Tcp,
            8080,
            private(port),
            Audience::Nodes(vec![pid(9)]),
        )],
    );
    let (mut pair, _keep) = ask(port_service_dialing(members(), table, to_loopback)).await;

    // when: A asks for it
    request(&mut pair, Proto::Tcp, 8080).await;

    // then: refusal, and nobody connected to the device
    assert_eq!(
        hear(&mut pair, 2).await,
        [PORT_FRAME_VERSION, PORT_CODE_REFUSED]
    );
    assert!(nobody_connected(&listener).await);
}

async fn listener() -> (TcpListener, u16) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    (l, port)
}

#[tokio::test]
async fn closed_device_address_is_refused_at_connect() {
    // given: a device whose address is a loopback one, with a listener behind it; the real path (no mapping)
    let (listener, port) = listener().await;
    let closed = SocketAddrV4::new([127, 0, 0, 1].into(), port);
    let table = PublishedPortsTable::with_devices(
        vec![],
        vec![device(Proto::Tcp, 8080, closed, Audience::All)],
    );
    let (mut pair, _keep) = ask(port_service(members(), table)).await;

    // when: A asks for it
    request(&mut pair, Proto::Tcp, 8080).await;

    // then: connect failed, and the listener saw nothing
    assert_eq!(
        hear(&mut pair, 2).await,
        [PORT_FRAME_VERSION, PORT_CODE_CONNECT_FAILED]
    );
    assert!(nobody_connected(&listener).await);
}

#[tokio::test]
async fn closed_udp_device_address_is_refused_at_connect() {
    // given: a UDP device with a loopback address and an echo behind it
    let echo = spawn_udp_echo().await;
    let closed = SocketAddrV4::new([127, 0, 0, 1].into(), echo);
    let table = PublishedPortsTable::with_devices(
        vec![],
        vec![device(Proto::Udp, 5000, closed, Audience::All)],
    );
    let (mut pair, _keep) = ask(port_service(members(), table)).await;

    // when: A asks for it
    request(&mut pair, Proto::Udp, 5000).await;

    // then: connect failed
    assert_eq!(
        hear(&mut pair, 2).await,
        [PORT_FRAME_VERSION, PORT_CODE_CONNECT_FAILED]
    );
}

/// The private address of this computer on its default route, if there is one.
fn own_private_address() -> Option<std::net::Ipv4Addr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    match sock.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if crate::exit::is_private_v4(ip) => Some(ip),
        _ => None,
    }
}

#[tokio::test]
async fn own_address_is_refused_at_connect() {
    let Some(own) = own_private_address() else {
        eprintln!("no private address on the default route — own address test skipped");
        return;
    };
    // given: a listener on the own private address, shared as a device; the real path
    let listener = TcpListener::bind((own, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let table = PublishedPortsTable::with_devices(
        vec![],
        vec![device(
            Proto::Tcp,
            8080,
            SocketAddrV4::new(own, port),
            Audience::All,
        )],
    );
    let (mut pair, _keep) = ask(port_service(members(), table)).await;

    // when: A asks for it
    request(&mut pair, Proto::Tcp, 8080).await;

    // then: connect failed, and the listener saw nothing
    assert_eq!(
        hear(&mut pair, 2).await,
        [PORT_FRAME_VERSION, PORT_CODE_CONNECT_FAILED]
    );
    assert!(nobody_connected(&listener).await);
}

#[tokio::test]
async fn udp_session_to_a_closed_address_sends_nothing() {
    // given: a session served towards a loopback device address, with a socket listening there
    let target = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = target.local_addr().unwrap().port();
    let closed = crate::ports_sharing::target::ShareTarget::Device(SocketAddrV4::new(
        [127, 0, 0, 1].into(),
        port,
    ));
    let (near, mut remote) = tokio::io::duplex(16 * 1024);
    let (recv, send) = tokio::io::split(near);
    let session = crate::ports_sharing::udp::UdpSession::new(
        Box::new(send),
        Box::new(recv),
        Duration::from_secs(5),
        None,
    );
    let serving =
        crate::node::output::spawn(crate::ports_sharing::udp::serve_udp_stream(session, closed));
    // when: the remote end sends a datagram frame
    let _ = remote.write_all(&datagram_frame(b"ping")).await;
    // then: the session ends and nothing reaches the address
    within("the session ends", serving).await.unwrap();
    let mut buf = [0u8; 16];
    let got = timeout(Duration::from_millis(100), target.recv_from(&mut buf)).await;
    assert!(got.is_err(), "a datagram reached a closed address");
}
