//! Tests of the places of `PortServer` on `NetStack` over `MemNet`: TCP streams to shared ports.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::members::membership::Members;
use crate::ports_sharing::places::Places;
use crate::ports_sharing::server::PortServer;
use crate::ports_sharing::sites::SitesTable;
use crate::ports_sharing::test_support::node;
use crate::ports_sharing::{
    encode_port_request, port_service_with_sites, Audience, LocalState, PortRequest, Proto,
    Published, PublishedPortsTable, PORT_CODE_BUSY, PORT_CODE_CONNECT_FAILED, PORT_CODE_OK,
    PORT_FRAME_VERSION,
};
use crate::transport::net::facade::test_support::{pid, within, Probe};
use crate::transport::net::{MemNet, NetStack, PeerConn, ServiceHandler, StreamPair, PORT};

/// Nodes A (the `seeds`, members of B) connected to B with `handler`.
struct Wired {
    conns: Vec<Arc<dyn PeerConn>>,
    _keep: (Arc<MemNet>, Vec<NetStack>),
}

async fn wire(handler: Arc<dyn ServiceHandler>, seeds: &[u8]) -> Wired {
    let net = MemNet::new();
    let b = node(&net, 2, handler);
    let (mut conns, mut stacks) = (Vec::new(), Vec::new());
    for &seed in seeds {
        let a = node(&net, seed, Probe::new());
        a.add_hints(b.invite_addrs()[0].clone());
        let conn = within("A connects to B", a.connect(pid(2), PORT)).await;
        conns.push(conn.expect("connect A to B"));
        stacks.push(a);
    }
    stacks.push(b);
    Wired {
        conns,
        _keep: (net, stacks),
    }
}

fn members_of(seeds: &[u8]) -> Members {
    let members = Members::default();
    for &seed in seeds {
        members.add_verified_conn(pid(seed));
    }
    members
}

/// A table with the TCP `port`, shared with everyone.
fn table_of(port: u16) -> PublishedPortsTable {
    PublishedPortsTable::new(vec![Published {
        proto: Proto::Tcp,
        port,
        name: "p".into(),
        audience: Audience::All,
    }])
}

/// B shares the TCP `port` with members 1 and 3; `places` are the places of B.
struct Rig {
    wired: Wired,
    table: PublishedPortsTable,
    places: Places,
}

async fn rig(port: u16, places: Places) -> Rig {
    let table = table_of(port);
    let server = PortServer {
        places: places.clone(),
        ..PortServer::base(members_of(&[1, 3]), table.clone(), Default::default())
    };
    let wired = wire(Arc::new(server), &[1, 3]).await;
    Rig {
        wired,
        table,
        places,
    }
}

/// Asks for `port` on a new stream; returns the stream and the reply code.
async fn ask(conn: &Arc<dyn PeerConn>, port: u16) -> (StreamPair, u8) {
    let mut pair = within("A opens a stream", conn.open())
        .await
        .expect("stream");
    let frame = encode_port_request(PortRequest {
        proto: Proto::Tcp,
        port,
    });
    pair.send.write_all(&frame).await.unwrap();
    let mut reply = [0u8; 2];
    within("reply", pair.recv.read_exact(&mut reply))
        .await
        .expect("a reply");
    assert_eq!(reply[0], PORT_FRAME_VERSION);
    (pair, reply[1])
}

/// `count` streams of `conn` to `port`, all open.
async fn open_streams(conn: &Arc<dyn PeerConn>, port: u16, count: usize) -> Vec<StreamPair> {
    let mut open = Vec::new();
    for _ in 0..count {
        let (pair, code) = ask(conn, port).await;
        assert_eq!(code, PORT_CODE_OK);
        open.push(pair);
    }
    open
}

async fn all_places_are_free(places: &Places) {
    let until = Instant::now() + Duration::from_secs(5);
    while places.tcp.live() != 0 {
        assert!(Instant::now() < until, "the place was not freed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A port nobody listens on.
async fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().port()
}

#[tokio::test]
async fn tcp_over_the_share_is_busy_and_the_target_is_not_dialed() {
    // given: five places, one member holds four, which is its share
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = target.local_addr().unwrap().port();
    let rig = rig(port, Places::new(5, 5)).await;
    let _open = open_streams(&rig.wired.conns[0], port, 4).await;
    for _ in 0..4 {
        within("the target accepts", target.accept()).await.unwrap();
    }

    // when: it asks for one more
    let (_over, code) = ask(&rig.wired.conns[0], port).await;

    // then: busy, and no connection reaches the target
    assert_eq!(code, PORT_CODE_BUSY);
    let dialed = tokio::time::timeout(Duration::from_millis(300), target.accept()).await;
    assert!(dialed.is_err(), "the target was dialed");
}

#[tokio::test]
async fn second_member_is_served_while_the_first_holds_its_share() {
    let port = crate::ports_sharing::test_support::tcp_echo().await;
    let rig = rig(port, Places::new(5, 5)).await;
    let _open = open_streams(&rig.wired.conns[0], port, 4).await;
    assert_eq!(ask(&rig.wired.conns[0], port).await.1, PORT_CODE_BUSY);
    assert_eq!(ask(&rig.wired.conns[1], port).await.1, PORT_CODE_OK);
}

#[tokio::test]
async fn closed_tcp_stream_frees_the_place() {
    // given: the only place is held
    let port = crate::ports_sharing::test_support::tcp_echo().await;
    let rig = rig(port, Places::new(1, 1)).await;
    let open = open_streams(&rig.wired.conns[0], port, 1).await;
    assert_eq!(rig.places.tcp.live(), 1);

    // when: the stream is closed
    drop(open);

    // then: the place is free again
    all_places_are_free(&rig.places).await;
    assert_eq!(ask(&rig.wired.conns[0], port).await.1, PORT_CODE_OK);
}

#[tokio::test]
async fn refused_target_frees_the_place() {
    let port = closed_port().await;
    let rig = rig(port, Places::new(1, 1)).await;
    assert_eq!(
        ask(&rig.wired.conns[0], port).await.1,
        PORT_CODE_CONNECT_FAILED
    );
    all_places_are_free(&rig.places).await;
    assert_eq!(
        ask(&rig.wired.conns[0], port).await.1,
        PORT_CODE_CONNECT_FAILED
    );
}

#[tokio::test]
async fn withdrawn_access_frees_the_tcp_place() {
    let port = crate::ports_sharing::test_support::tcp_echo().await;
    let rig = rig(port, Places::new(1, 1)).await;
    let _open = open_streams(&rig.wired.conns[0], port, 1).await;
    assert_eq!(rig.places.tcp.live(), 1);
    rig.table.set_published(Vec::new());
    all_places_are_free(&rig.places).await;
}

#[tokio::test]
async fn busy_reply_keeps_the_state_of_the_row() {
    // given: no place at all, the port was never tried
    let port = crate::ports_sharing::test_support::tcp_echo().await;
    let rig = rig(port, Places::new(0, 0)).await;

    // when: a member asks
    assert_eq!(ask(&rig.wired.conns[0], port).await.1, PORT_CODE_BUSY);

    // then: the state is still unknown
    assert_eq!(rig.table.published_with_state()[0].1, LocalState::Unknown);
}

#[tokio::test]
async fn busy_lines_are_thinned_and_every_request_gets_a_reply() {
    // given: no place at all
    let port = closed_port().await;
    let rig = rig(port, Places::new(0, 0)).await;

    // when: three requests in a row
    for _ in 0..3 {
        assert_eq!(ask(&rig.wired.conns[0], port).await.1, PORT_CODE_BUSY);
    }

    // then: one line, and the other two are counted for the next one
    let marker = format!(": port {port}: busy: 0 streams open, limit 0");
    let lines = crate::node::output::log_page(0, 100_000).lines;
    let told = lines
        .iter()
        .filter(|l| l.tag == "port" && l.text.ends_with(&marker));
    assert_eq!(told.count(), 1);
    let later = Instant::now() + Duration::from_secs(11);
    assert_eq!(rig.places.tcp.busy_line_due(pid(1), later), Some(2));
}

#[tokio::test]
async fn the_node_service_uses_the_process_places() {
    // given: member 201 holds its whole share of the places of the process
    let process = Places::process();
    let _held: Vec<_> =
        std::iter::from_fn(|| process.tcp.try_admit(pid(201), Instant::now()).ok()).collect();
    // another member keeps the places tight when a test next to this one frees its place
    let _others: Vec<_> = (0..20)
        .map(|_| {
            process
                .tcp
                .try_admit(pid(203), Instant::now())
                .expect("a place")
        })
        .collect();
    let port = crate::ports_sharing::test_support::tcp_echo().await;
    let (members, sites) = (members_of(&[201]), SitesTable::new(Vec::new()));
    let node_service =
        port_service_with_sites(members.clone(), table_of(port), sites, Default::default());
    let own = PortServer::base(members, table_of(port), Default::default());

    // when: it asks the service of the node, and a handler with places of its own
    let from_node = wire(node_service, &[201]).await;
    let from_own = wire(Arc::new(own), &[201]).await;

    // then: only the service of the node is busy
    assert_eq!(ask(&from_node.conns[0], port).await.1, PORT_CODE_BUSY);
    assert_eq!(ask(&from_own.conns[0], port).await.1, PORT_CODE_OK);
}
