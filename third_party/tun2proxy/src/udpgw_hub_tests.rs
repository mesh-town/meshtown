//! The hub, end to end: `run_with_router` on a fake device against a fake gateway server on loopback.

use crate::{ArgDns, Args, Proto, ProxyParameters, ProxyType, SessionRouter, run_with_router, virtual_dns};
use etherparse::{NetSlice, PacketBuilder, SlicedPacket, TransportSlice};
use socks5_impl::{Address, AsyncStreamOperation, UserKey};
use std::{
    io,
    net::SocketAddr,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::udpgw::{Packet, UdpFlag, UdpgwHeader};

const WAIT: Duration = Duration::from_secs(3);
const QUIET: Duration = Duration::from_millis(300);

struct Device {
    inbound: UnboundedReceiver<Vec<u8>>,
    outbound: UnboundedSender<Vec<u8>>,
}

impl AsyncRead for Device {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.inbound.poll_recv(cx) {
            Poll::Ready(Some(packet)) => {
                buf.put_slice(&packet);
                Poll::Ready(Ok(()))
            }
            Poll::Ready(None) => Poll::Ready(Ok(())),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl AsyncWrite for Device {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let _ = self.outbound.send(buf.to_vec());
        Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

struct FlagRouter(Arc<AtomicBool>);

impl SessionRouter for FlagRouter {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        self.0.load(Ordering::SeqCst).then(|| UserKey::new("marked", ""))
    }
}

struct Rig {
    to_device: UnboundedSender<Vec<u8>>,
    from_device: UnboundedReceiver<Vec<u8>>,
    listener: TcpListener,
    stop: CancellationToken,
}

impl Rig {
    async fn start(tune: impl FnOnce(&mut Args), router: Arc<dyn SessionRouter>) -> Rig {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut args = Args::default();
        args.proxy(ProxyParameters::new(ProxyType::None, None, None));
        args.setup(false).udpgw_server(listener.local_addr().unwrap());
        tune(&mut args);
        let (to_device, inbound) = unbounded_channel();
        let (outbound, from_device) = unbounded_channel();
        let stop = CancellationToken::new();
        #[allow(clippy::disallowed_methods)]
        tokio::spawn(run_with_router(Device { inbound, outbound }, 1500, args, router, stop.clone()));
        Rig {
            to_device,
            from_device,
            listener,
            stop,
        }
    }

    async fn plain(tune: impl FnOnce(&mut Args)) -> Rig {
        Rig::start(tune, Arc::new(crate::router::NoRouter)).await
    }

    fn send(&self, src_port: u16, dst: [u8; 4], dst_port: u16, payload: &[u8]) {
        let mut packet = Vec::new();
        PacketBuilder::ipv4([10, 0, 0, 2], dst, 64)
            .udp(src_port, dst_port)
            .write(&mut packet, payload)
            .unwrap();
        self.to_device.send(packet).unwrap();
    }

    async fn accept(&self) -> TcpStream {
        timeout(WAIT, self.listener.accept())
            .await
            .expect("no gateway connection")
            .unwrap()
            .0
    }

    async fn no_new_connection(&self) {
        assert!(
            timeout(QUIET, self.listener.accept()).await.is_err(),
            "unexpected extra gateway connection"
        );
    }

    /// The next packet written to the device: (source, destination, payload).
    async fn device_packet(&mut self) -> Option<(SocketAddr, SocketAddr, Vec<u8>)> {
        let bytes = timeout(QUIET, self.from_device.recv()).await.ok()??;
        let sliced = SlicedPacket::from_ip(&bytes).unwrap();
        let Some(NetSlice::Ipv4(ip)) = &sliced.net else {
            panic!("not ipv4")
        };
        let Some(TransportSlice::Udp(udp)) = &sliced.transport else {
            panic!("not udp")
        };
        let src = SocketAddr::new(ip.header().source_addr().into(), udp.source_port());
        let dst = SocketAddr::new(ip.header().destination_addr().into(), udp.destination_port());
        Some((src, dst, udp.payload().to_vec()))
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

async fn frame(conn: &mut TcpStream) -> Packet {
    timeout(WAIT, Packet::retrieve_from_async_stream(conn))
        .await
        .expect("no frame")
        .unwrap()
}

async fn reply(conn: &mut TcpStream, conn_id: u16, from: &str, payload: &[u8]) {
    let address = Address::from(from.parse::<SocketAddr>().unwrap());
    let packet = Packet::new(UdpgwHeader::new(UdpFlag::DATA, conn_id), Some(address), payload);
    conn.write_all(&Vec::<u8>::from(packet)).await.unwrap();
}

fn socket(text: &str) -> Option<Address> {
    Some(Address::from(text.parse::<SocketAddr>().unwrap()))
}

#[tokio::test]
async fn one_source_shares_one_gateway_connection() {
    let rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    rig.send(5000, [192, 0, 2, 2], 7, b"two");
    let mut conn = rig.accept().await;
    let (a, b) = (frame(&mut conn).await, frame(&mut conn).await);
    assert_eq!(a.header.conn_id, b.header.conn_id);
    assert_eq!((a.address, a.data), (socket("192.0.2.1:7"), b"one".to_vec()));
    assert_eq!((b.address, b.data), (socket("192.0.2.2:7"), b"two".to_vec()));
    rig.no_new_connection().await;
}

#[tokio::test]
async fn reply_comes_back_from_its_sender() {
    let mut rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    rig.send(5000, [192, 0, 2, 2], 7, b"two");
    let mut conn = rig.accept().await;
    let id = frame(&mut conn).await.header.conn_id;
    frame(&mut conn).await;
    reply(&mut conn, id, "192.0.2.2:7", b"pong").await;
    let (from, to, payload) = rig.device_packet().await.expect("no reply in the device");
    assert_eq!(
        (from, to, payload),
        ("192.0.2.2:7".parse().unwrap(), "10.0.0.2:5000".parse().unwrap(), b"pong".to_vec())
    );
}

#[tokio::test]
async fn reply_from_unknown_sender_is_dropped() {
    let mut rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    let mut conn = rig.accept().await;
    let id = frame(&mut conn).await.header.conn_id;
    reply(&mut conn, id, "192.0.2.9:7", b"stray").await;
    assert!(
        rig.device_packet().await.is_none(),
        "a reply from an unknown sender reached the device"
    );
    reply(&mut conn, id, "192.0.2.1:7", b"ok").await;
    let (from, _, payload) = rig.device_packet().await.expect("the hub died after a stray reply");
    assert_eq!((from, payload), ("192.0.2.1:7".parse().unwrap(), b"ok".to_vec()));
}

#[tokio::test]
async fn two_sources_get_two_connections() {
    let rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"a");
    rig.send(5001, [192, 0, 2, 1], 7, b"b");
    let (mut first, mut second) = (rig.accept().await, rig.accept().await);
    assert_ne!(frame(&mut first).await.data, frame(&mut second).await.data);
}

#[tokio::test]
async fn dns_keeps_one_connection_per_pair() {
    let rig = Rig::plain(|args| {
        args.dns(ArgDns::Direct);
    })
    .await;
    rig.send(5000, [192, 0, 2, 1], 53, b"q1");
    rig.send(5000, [192, 0, 2, 2], 53, b"q2");
    let (mut first, mut second) = (rig.accept().await, rig.accept().await);
    assert_ne!(frame(&mut first).await.address, frame(&mut second).await.address);
}

/// A minimal DNS query for `<label>.test`, type A.
fn dns_query(label: &str) -> Vec<u8> {
    let mut query = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in [label, "test"] {
        query.push(part.len() as u8);
        query.extend_from_slice(part.as_bytes());
    }
    query.extend_from_slice(&[0, 0, 1, 0, 1]);
    query
}

#[tokio::test]
async fn virtual_dns_destination_keeps_its_own_connection() {
    let _guard = crate::SHARED_TABLE_TEST_LOCK.lock().await;
    let pool = "198.19.200.0/24".parse().unwrap();
    let table = virtual_dns::shared(pool);
    let (a, b) = {
        let mut table = table.lock().await;
        (
            table.generate_query(&dns_query("a")).unwrap().2,
            table.generate_query(&dns_query("b")).unwrap().2,
        )
    };
    let rig = Rig::plain(|args| {
        args.dns(ArgDns::Virtual).virtual_dns_pool = pool;
    })
    .await;
    let octets = |ip: std::net::IpAddr| match ip {
        std::net::IpAddr::V4(v4) => v4.octets(),
        std::net::IpAddr::V6(_) => unreachable!(),
    };
    rig.send(5000, octets(a), 7, b"a");
    rig.send(5000, octets(b), 7, b"b");
    let (mut first, mut second) = (rig.accept().await, rig.accept().await);
    let mut names = vec![
        frame(&mut first).await.address.unwrap().to_string(),
        frame(&mut second).await.address.unwrap().to_string(),
    ];
    names.sort();
    assert_eq!(names, ["a.test:7", "b.test:7"]);
}

#[tokio::test]
async fn route_change_gets_its_own_connection() {
    let marked = Arc::new(AtomicBool::new(false));
    let rig = Rig::start(|_| {}, Arc::new(FlagRouter(marked.clone()))).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"a");
    let mut first = rig.accept().await;
    frame(&mut first).await;
    marked.store(true, Ordering::SeqCst);
    // The router answer is remembered for a short time: wait until the old answer expires.
    tokio::time::sleep(Duration::from_millis(2100)).await;
    rig.send(5000, [192, 0, 2, 2], 7, b"b");
    let mut second = rig.accept().await;
    assert_eq!(frame(&mut second).await.data, b"b".to_vec());
}

#[tokio::test]
async fn source_comes_back_after_its_hub_ended() {
    let mut rig = Rig::plain(|args| args.udp_timeout = 1).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    let mut conn = rig.accept().await;
    frame(&mut conn).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"again");
    // The connection went back to the pool and is reused, or a new one is opened.
    let (mut conn, packet) = tokio::select! {
        packet = frame(&mut conn) => (conn, packet),
        accepted = rig.listener.accept() => {
            let mut fresh = accepted.unwrap().0;
            let packet = frame(&mut fresh).await;
            (fresh, packet)
        }
    };
    assert_eq!(packet.data, b"again".to_vec());
    reply(&mut conn, packet.header.conn_id, "192.0.2.1:7", b"back").await;
    let (_, _, payload) = rig.device_packet().await.expect("no reply after the hub restarted");
    assert_eq!(payload, b"back".to_vec());
}

async fn error_frame(conn: &mut TcpStream, conn_id: u16) {
    conn.write_all(&Vec::<u8>::from(Packet::build_error_packet(conn_id))).await.unwrap();
}

async fn expect_reply(rig: &mut Rig, from: &str, payload: &[u8]) {
    let (got_from, _, got) = rig.device_packet().await.expect("no reply in the device");
    assert_eq!((got_from, got), (from.parse().unwrap(), payload.to_vec()));
}

#[tokio::test]
async fn reply_for_retired_conn_id_is_dropped() {
    let mut rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    let mut conn = rig.accept().await;
    let id = frame(&mut conn).await.header.conn_id;
    reply(&mut conn, id.wrapping_add(1), "192.0.2.1:7", b"late").await;
    assert!(
        rig.device_packet().await.is_none(),
        "a reply for another conn_id reached the device"
    );
    reply(&mut conn, id, "192.0.2.1:7", b"ok").await;
    expect_reply(&mut rig, "192.0.2.1:7", b"ok").await;
}

#[tokio::test]
async fn error_frame_keeps_the_hub() {
    let mut rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    rig.send(5000, [192, 0, 2, 2], 7, b"two");
    let mut conn = rig.accept().await;
    let id = frame(&mut conn).await.header.conn_id;
    frame(&mut conn).await;
    error_frame(&mut conn, id).await;
    reply(&mut conn, id, "192.0.2.1:7", b"ok").await;
    expect_reply(&mut rig, "192.0.2.1:7", b"ok").await;
    rig.no_new_connection().await;
}

#[tokio::test]
async fn new_flow_to_known_destination_gets_replies() {
    let mut rig = Rig::plain(|args| args.udp_timeout = 3).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"a");
    rig.send(5000, [192, 0, 2, 2], 7, b"b");
    let mut conn = rig.accept().await;
    let id = frame(&mut conn).await.header.conn_id;
    frame(&mut conn).await;
    // Flow B keeps the hub alive while flow A runs out.
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        rig.send(5000, [192, 0, 2, 2], 7, b"b");
    }
    rig.send(5000, [192, 0, 2, 1], 7, b"a2");
    loop {
        let packet = frame(&mut conn).await;
        assert_eq!(packet.header.conn_id, id, "the hub changed its conn_id");
        if packet.data == b"a2".to_vec() {
            break;
        }
    }
    rig.no_new_connection().await;
    reply(&mut conn, id, "192.0.2.1:7", b"back").await;
    expect_reply(&mut rig, "192.0.2.1:7", b"back").await;
}

#[tokio::test]
async fn gateway_close_opens_a_fresh_connection() {
    let mut rig = Rig::plain(|_| {}).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"one");
    let mut conn = rig.accept().await;
    frame(&mut conn).await;
    drop(conn);
    tokio::time::sleep(QUIET).await;
    rig.send(5000, [192, 0, 2, 1], 7, b"again");
    let mut fresh = rig.accept().await;
    let packet = frame(&mut fresh).await;
    assert_eq!(packet.data, b"again".to_vec());
    reply(&mut fresh, packet.header.conn_id, "192.0.2.1:7", b"back").await;
    expect_reply(&mut rig, "192.0.2.1:7", b"back").await;
}

#[path = "udpgw_hub_pause_tests.rs"]
mod pause;

#[path = "udpgw_hub_expiry_tests.rs"]
mod expiry;

#[path = "route_stage_tests.rs"]
mod route_stage;
