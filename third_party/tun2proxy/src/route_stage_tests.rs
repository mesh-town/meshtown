//! The accept loop must not wait for route lookups: slow lookups of any protocol leave other sessions alone.

use super::*;
use std::{collections::BTreeSet, sync::atomic::AtomicUsize, time::Instant};
use tokio::io::AsyncReadExt;

type Seen = (String, SocketAddr);

struct Bench {
    to_device: UnboundedSender<Vec<u8>>,
    from_device: UnboundedReceiver<Vec<u8>>,
    seen: UnboundedReceiver<Seen>,
    stop: CancellationToken,
}

impl Bench {
    /// `socks`: the gateway sits behind a fake SOCKS5 proxy that reports the user name of each connection.
    async fn start(socks: bool, tune: impl FnOnce(&mut Args), router: Arc<dyn SessionRouter>) -> Bench {
        let _ = env_logger::Builder::new()
            .filter_module("tun2proxy", log::LevelFilter::Debug)
            .is_test(true)
            .try_init();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (seen_tx, seen) = unbounded_channel();
        #[allow(clippy::disallowed_methods)]
        tokio::spawn(serve(listener, socks, seen_tx));
        let mut args = Args::default();
        let kind = if socks { ProxyType::Socks5 } else { ProxyType::None };
        args.proxy(ProxyParameters::new(kind, socks.then(|| Address::from(addr)), None));
        args.setup(false).udpgw_server(addr);
        tune(&mut args);
        let (to_device, inbound) = unbounded_channel();
        let (outbound, from_device) = unbounded_channel();
        let stop = CancellationToken::new();
        #[allow(clippy::disallowed_methods)]
        tokio::spawn(run_with_router(Device { inbound, outbound }, 1500, args, router, stop.clone()));
        Bench {
            to_device,
            from_device,
            seen,
            stop,
        }
    }

    fn send_udp(&self, src_port: u16, dst: [u8; 4], payload: &[u8]) {
        let mut packet = Vec::new();
        PacketBuilder::ipv4([10, 0, 0, 2], dst, 64)
            .udp(src_port, 7)
            .write(&mut packet, payload)
            .unwrap();
        self.to_device.send(packet).unwrap();
    }

    /// Opens a TCP connection to the tunnel: SYN, then the ACK of the answer.
    async fn open_tcp(&mut self, src_port: u16, dst: [u8; 4]) {
        let mut syn = Vec::new();
        let builder = || PacketBuilder::ipv4([10, 0, 0, 2], dst, 64);
        builder().tcp(src_port, 80, 1, 4096).syn().write(&mut syn, &[]).unwrap();
        self.to_device.send(syn).unwrap();
        let answer = timeout(Duration::from_secs(2), self.from_device.recv()).await.unwrap().unwrap();
        let Some(TransportSlice::Tcp(tcp)) = SlicedPacket::from_ip(&answer).unwrap().transport else {
            panic!("no SYN-ACK")
        };
        let mut ack = Vec::new();
        let next = tcp.sequence_number().wrapping_add(1);
        builder().tcp(src_port, 80, 2, 4096).ack(next).write(&mut ack, &[]).unwrap();
        self.to_device.send(ack).unwrap();
    }

    /// Waits for the next UDP packet at the device.
    async fn udp_reply(&mut self) {
        while let Some(bytes) = self.from_device.recv().await {
            if let Some(TransportSlice::Udp(_)) = SlicedPacket::from_ip(&bytes).unwrap().transport {
                return;
            }
        }
    }

    /// Last source octet of the next packet at the device.
    async fn replies_one(&mut self) -> u8 {
        loop {
            let bytes = self.from_device.recv().await.expect("device closed");
            if let Some(NetSlice::Ipv4(ip)) = SlicedPacket::from_ip(&bytes).unwrap().net {
                return ip.header().source_addr().octets()[3];
            }
        }
    }

    /// Everything the gateway saw until it was quiet for `window`.
    async fn gateway_frames(&mut self, window: Duration) -> Vec<Seen> {
        let mut frames = Vec::new();
        while let Ok(Some(frame)) = timeout(window, self.seen.recv()).await {
            frames.push(frame);
        }
        frames
    }

    /// Last source octets of the replies that reach the device until it is quiet for `window`.
    async fn replies(&mut self, window: Duration) -> Vec<u8> {
        let mut from = Vec::new();
        while let Ok(Some(bytes)) = timeout(window, self.from_device.recv()).await {
            if let Some(NetSlice::Ipv4(ip)) = SlicedPacket::from_ip(&bytes).unwrap().net {
                from.push(ip.header().source_addr().octets()[3]);
            }
        }
        from
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

async fn serve(listener: TcpListener, socks: bool, seen: UnboundedSender<Seen>) {
    while let Ok((conn, _)) = listener.accept().await {
        #[allow(clippy::disallowed_methods)]
        tokio::spawn(gateway(conn, socks, seen.clone()));
    }
}

/// Answers every data frame with `pong` and reports it with the user name of the connection.
async fn gateway(mut conn: TcpStream, socks: bool, seen: UnboundedSender<Seen>) {
    let tag = if socks {
        socks_handshake(&mut conn).await.unwrap_or_default()
    } else {
        String::new()
    };
    while let Ok(packet) = Packet::retrieve_from_async_stream(&mut conn).await {
        let Some(Address::SocketAddress(dst)) = packet.address.clone() else {
            continue;
        };
        let _ = seen.send((tag.clone(), dst));
        let answer = Packet::new(UdpgwHeader::new(UdpFlag::DATA, packet.header.conn_id), packet.address, b"pong");
        if conn.write_all(&Vec::<u8>::from(answer)).await.is_err() {
            break;
        }
    }
}

/// The server side of SOCKS5 with user name and password; returns the user name.
async fn socks_handshake(conn: &mut TcpStream) -> io::Result<String> {
    let mut head = [0u8; 2];
    conn.read_exact(&mut head).await?;
    let mut methods = vec![0u8; head[1] as usize];
    conn.read_exact(&mut methods).await?;
    let auth = methods.contains(&2);
    conn.write_all(&[5, if auth { 2 } else { 0 }]).await?;
    let mut name = String::new();
    if auth {
        let mut ver_len = [0u8; 2];
        conn.read_exact(&mut ver_len).await?;
        let mut user = vec![0u8; ver_len[1] as usize];
        conn.read_exact(&mut user).await?;
        let mut pass_len = [0u8; 1];
        conn.read_exact(&mut pass_len).await?;
        let mut pass = vec![0u8; pass_len[0] as usize];
        conn.read_exact(&mut pass).await?;
        name = String::from_utf8_lossy(&user).into_owned();
        conn.write_all(&[1, 0]).await?;
    }
    let mut request = [0u8; 4];
    conn.read_exact(&mut request).await?;
    let rest = match request[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        _ => {
            let mut len = [0u8; 1];
            conn.read_exact(&mut len).await?;
            len[0] as usize + 2
        }
    };
    conn.read_exact(&mut vec![0u8; rest]).await?;
    conn.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    Ok(name)
}

type Answer = (Duration, Option<UserKey>);

/// A router that sleeps and answers as `F` says.
struct DelayRouter<F: Fn(SocketAddr, Proto) -> Answer + Send + Sync>(F);

impl<F: Fn(SocketAddr, Proto) -> Answer + Send + Sync> SessionRouter for DelayRouter<F> {
    fn credentials(&self, src: SocketAddr, proto: Proto) -> Option<UserKey> {
        let (delay, key) = (self.0)(src, proto);
        std::thread::sleep(delay);
        key
    }
}

fn last_octet(addr: &SocketAddr) -> u8 {
    match addr {
        SocketAddr::V4(a) => a.ip().octets()[3],
        SocketAddr::V6(_) => 0,
    }
}

fn octets_of(frames: &[Seen], tag: &str) -> BTreeSet<u8> {
    frames.iter().filter(|(t, _)| t == tag).map(|(_, a)| last_octet(a)).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_lookups_do_not_stall_accept() {
    let router = DelayRouter(|_, _| (Duration::from_millis(300), None));
    let mut bench = Bench::start(false, |args| args.udp_timeout = 1, Arc::new(router)).await;
    for i in 1..=12u8 {
        bench.send_udp(5000 + u16::from(i), [192, 0, 2, i], b"first");
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    for i in 1..=12u8 {
        bench.send_udp(5000 + u16::from(i), [192, 0, 2, i], b"second");
    }
    let frames = bench.gateway_frames(Duration::from_secs(2)).await;
    let replies = bench.replies(Duration::from_millis(500)).await;
    for i in 1..=12u8 {
        let at_gateway = frames.iter().filter(|(_, a)| last_octet(a) == i).count();
        let at_device = replies.iter().filter(|&&from| from == i).count();
        assert_eq!((at_gateway, at_device), (2, 2), "flow {i}: gateway frames, device replies");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tcp_lookup_does_not_delay_udp() {
    let router = DelayRouter(|_, proto| {
        let slow = proto == Proto::Tcp;
        (if slow { Duration::from_secs(2) } else { Duration::ZERO }, None)
    });
    let mut bench = Bench::start(false, |_| {}, Arc::new(router)).await;
    bench.open_tcp(6000, [192, 0, 2, 9]).await;
    let started = Instant::now();
    tokio::time::sleep(Duration::from_millis(200)).await;
    bench.send_udp(5000, [192, 0, 2, 1], b"quick");
    let reply = timeout(Duration::from_secs(4), bench.udp_reply()).await;
    let waited = started.elapsed();
    assert!(reply.is_ok(), "no UDP reply at all");
    assert!(
        waited < Duration::from_millis(1800),
        "UDP reply came after {waited:?}, behind the TCP lookup"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_session_gets_its_own_route() {
    let router = DelayRouter(|src, _| match src.port() {
        5001 => (Duration::from_millis(400), Some(UserKey::new("slow-key", ""))),
        _ => (Duration::from_millis(50), Some(UserKey::new("fast-key", ""))),
    });
    let mut bench = Bench::start(true, |_| {}, Arc::new(router)).await;
    bench.send_udp(5001, [192, 0, 2, 1], b"slow");
    bench.send_udp(5002, [192, 0, 2, 2], b"fast");
    let frames = bench.gateway_frames(Duration::from_secs(2)).await;
    assert_eq!(octets_of(&frames, "slow-key"), BTreeSet::from([1]), "frames: {frames:?}");
    assert_eq!(octets_of(&frames, "fast-key"), BTreeSet::from([2]), "frames: {frames:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_lookup_frees_session_slot() {
    let router = DelayRouter(|src, _| {
        assert_ne!(src.port(), 5000, "the router fails on purpose");
        (Duration::ZERO, None)
    });
    let mut bench = Bench::start(false, |args| args.max_sessions = 1, Arc::new(router)).await;
    bench.send_udp(5000, [192, 0, 2, 1], b"doomed");
    tokio::time::sleep(Duration::from_millis(300)).await;
    bench.send_udp(5001, [192, 0, 2, 2], b"fine");
    let frames = bench.gateway_frames(Duration::from_secs(1)).await;
    assert_eq!(octets_of(&frames, ""), BTreeSet::from([2]), "frames: {frames:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lookups_run_at_most_64_at_a_time() {
    static NOW: AtomicUsize = AtomicUsize::new(0);
    static MOST: AtomicUsize = AtomicUsize::new(0);
    let router = DelayRouter(|_, _| {
        let now = NOW.fetch_add(1, Ordering::SeqCst) + 1;
        MOST.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(150));
        NOW.fetch_sub(1, Ordering::SeqCst);
        (Duration::ZERO, None)
    });
    let mut bench = Bench::start(false, |_| {}, Arc::new(router)).await;
    for i in 0..100u8 {
        bench.send_udp(5000 + u16::from(i), [192, 0, 2, i + 1], b"x");
    }
    let frames = bench.gateway_frames(Duration::from_secs(2)).await;
    assert_eq!(frames.len(), 100, "every flow gets through");
    let most = MOST.load(Ordering::SeqCst);
    assert!((2..=64).contains(&most), "most lookups at once: {most}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn blocking_lookups_leave_runtime_free() {
    let router = DelayRouter(|src, _| {
        let slow = (5001..=5004).contains(&src.port());
        (if slow { Duration::from_secs(2) } else { Duration::ZERO }, None)
    });
    let mut bench = Bench::start(false, |_| {}, Arc::new(router)).await;
    for i in 1..=4u8 {
        bench.send_udp(5000 + u16::from(i), [192, 0, 2, i], b"slow");
    }
    // not a runtime timer: blocked workers would stall it too
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    bench.send_udp(5100, [192, 0, 2, 100], b"quick");
    let mut from = 0;
    while from != 100 {
        let reply = timeout(Duration::from_secs(4), bench.replies_one()).await;
        from = reply.expect("no reply at all");
    }
    let waited = started.elapsed();
    assert!(
        waited < Duration::from_millis(600),
        "reply came after {waited:?}, behind blocked lookups"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ended_loop_stops_waiting_lookups() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let router = DelayRouter(|_, _| {
        CALLS.fetch_add(1, Ordering::SeqCst);
        (Duration::from_millis(150), None)
    });
    let bench = Bench::start(false, |_| {}, Arc::new(router)).await;
    for i in 0..100u8 {
        bench.send_udp(5000 + u16::from(i), [192, 0, 2, i + 1], b"x");
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    bench.stop.cancel();
    tokio::time::sleep(Duration::from_millis(30)).await;
    let at_stop = CALLS.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let later = CALLS.load(Ordering::SeqCst);
    assert_eq!((at_stop, later), (at_stop, at_stop), "lookups went on after the stop");
}
