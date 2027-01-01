//! Helpers of the site tests: a host node B (seed 2) over `MemNet` with fake lookup and connection,
//! peer nodes A1 and A3 (members) and A4 (not a member).

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Notify;

use super::gate::{LookupGate, MAX_LOOKUPS};
use super::reach::SiteIo;
use super::table::SitesTable;
use super::types::Site;
use crate::exit::site_address_unless_own;
use crate::members::membership::Members;
use crate::ports_sharing::frame::{encode_site_request, SiteRequest, PORT_FRAME_VERSION};
use crate::ports_sharing::places::Places;
use crate::ports_sharing::server::PortServer;
use crate::ports_sharing::test_support::node;
use crate::ports_sharing::{Audience, PublishedPortsTable};
use crate::transport::net::facade::test_support::{pid, within, Probe};
use crate::transport::net::{MemNet, NetStack, PeerConn, StreamPair, PORT};

/// An address the host owns in these tests.
pub(crate) const OWN: &str = "10.20.30.41";
/// The address of the site in these tests.
pub(crate) const SITE_IP: &str = "10.20.30.40";

pub(crate) fn ip(text: &str) -> IpAddr {
    text.parse().expect(text)
}

/// What the fake lookup does.
#[derive(Clone)]
pub(crate) enum Answer {
    Ips(Vec<IpAddr>),
    Error,
    /// The answer waits for `notify_one` on the gate.
    Gate(Arc<Notify>, Vec<IpAddr>),
}

/// What the fake lookup and connection were asked.
#[derive(Clone, Default)]
pub(crate) struct Calls {
    pub(super) lookups: Arc<Mutex<Vec<String>>>,
    pub(super) connects: Arc<Mutex<Vec<SocketAddr>>>,
}

impl Calls {
    pub(crate) fn lookups(&self) -> Vec<String> {
        self.lookups.lock().unwrap().clone()
    }
    pub(crate) fn connects(&self) -> Vec<SocketAddr> {
        self.connects.lock().unwrap().clone()
    }
}

/// The normal address check with `OWN` as the own address; the lookup answers `answer`; every connection
/// goes to loopback `port`, the asked address is recorded.
pub(crate) fn fake_io(calls: &Calls, answer: Answer, port: u16) -> SiteIo {
    let (lookups, connects) = (calls.lookups.clone(), calls.connects.clone());
    SiteIo {
        allowed: Arc::new(|a| site_address_unless_own(a, |own| own == ip(OWN))),
        lookup: Arc::new(move |name| {
            lookups.lock().unwrap().push(name);
            let answer = answer.clone();
            Box::pin(async move {
                match answer {
                    Answer::Ips(ips) => Ok(ips),
                    Answer::Error => Err(io::Error::new(io::ErrorKind::NotFound, "no name")),
                    Answer::Gate(gate, ips) => {
                        gate.notified().await;
                        Ok(ips)
                    }
                }
            })
        }),
        connect: Arc::new(move |addr| {
            connects.lock().unwrap().push(addr);
            Box::pin(TcpStream::connect(SocketAddr::from(([127, 0, 0, 1], port))))
        }),
        gate: LookupGate::new(MAX_LOOKUPS),
    }
}

pub(crate) fn site(name: &str, ports: &[u16], audience: Audience) -> Site {
    Site {
        name: name.into(),
        ports: ports.to_vec(),
        audience,
    }
}

pub(super) struct Rig {
    pub(super) members: Members,
    pub(super) sites: SitesTable,
    pub(super) calls: Calls,
    conns: Vec<Arc<dyn PeerConn>>,
    _keep: (Arc<MemNet>, Vec<NetStack>),
}

/// Host B shares `sites`; the lookup answers `answer`, connections go to loopback `port`.
pub(super) async fn rig(sites: Vec<Site>, answer: Answer, port: u16) -> Rig {
    let calls = Calls::default();
    let io = fake_io(&calls, answer, port);
    rig_with(sites, calls, io).await
}

/// Like `rig`, with the three site steps given.
pub(super) async fn rig_with(sites: Vec<Site>, calls: Calls, io: SiteIo) -> Rig {
    rig_placed(sites, calls, io, Places::new(512, 256)).await
}

/// Like `rig_with`, with the places of the host given.
pub(super) async fn rig_placed(sites: Vec<Site>, calls: Calls, io: SiteIo, places: Places) -> Rig {
    let members = Members::default();
    members.add_verified_conn(pid(1));
    members.add_verified_conn(pid(3));
    let table = SitesTable::new(sites);
    let server = PortServer {
        sites: table.clone(),
        site_io: io,
        places,
        ..PortServer::base(
            members.clone(),
            PublishedPortsTable::new(vec![]),
            Default::default(),
        )
    };
    let net = MemNet::new();
    let b = node(&net, 2, Arc::new(server));
    let mut stacks = Vec::new();
    let mut conns = Vec::new();
    for seed in [1u8, 3, 4] {
        let a = node(&net, seed, Probe::new());
        a.add_hints(b.invite_addrs()[0].clone());
        let conn = within("A connects to B", a.connect(pid(2), PORT)).await;
        conns.push(conn.expect("connect A to B"));
        stacks.push(a);
    }
    stacks.push(b);
    Rig {
        members,
        sites: table,
        calls,
        conns,
        _keep: (net, stacks),
    }
}

impl Rig {
    /// A new stream of guest `seed` (1 and 3 are members, 4 is not).
    pub(super) async fn stream(&self, seed: u8) -> StreamPair {
        let conn = &self.conns[[1u8, 3, 4].iter().position(|s| *s == seed).unwrap()];
        within("A opens a stream", conn.open())
            .await
            .expect("stream")
    }

    /// Sends a site request and returns the reply code.
    pub(super) async fn ask(&self, seed: u8, name: &str, port: u16) -> (StreamPair, u8) {
        let mut pair = self.stream(seed).await;
        let frame = encode_site_request(&SiteRequest {
            name: name.into(),
            port,
        });
        pair.send.write_all(&frame).await.unwrap();
        let code = reply_code(&mut pair).await;
        (pair, code)
    }
}

/// Reads the two bytes of a reply and returns the code.
pub(super) async fn reply_code(pair: &mut StreamPair) -> u8 {
    let mut reply = [0u8; 2];
    within("reply", pair.recv.read_exact(&mut reply))
        .await
        .expect("a reply");
    assert_eq!(reply[0], PORT_FRAME_VERSION);
    reply[1]
}

/// The guest side after a cut: reading ends with no data.
pub(super) async fn sees_end(pair: &mut StreamPair) {
    let mut buf = [0u8; 16];
    match within("the stream ends", pair.recv.read(&mut buf)).await {
        Ok(0) | Err(_) => {}
        Ok(n) => panic!("data after the cut: {n} bytes"),
    }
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

/// Waits until `ok` holds.
pub(super) async fn eventually(what: &str, mut ok: impl FnMut() -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !ok() {
        assert!(std::time::Instant::now() < until, "not reached: {what}");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}
