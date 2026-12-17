//! Rig of the used-site tests: a guest, a site host, an exit and one more member over `MemNet`, and a counter on
//! every other way a connection could leave the guest: the exit, the direct path, the DNS resolver and a
//! member that is not the host of the name.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::config::config_file::NetSlotId;
use crate::exit::{PeerConnPool, EXIT_CODE_OK, EXIT_PROTOCOL_VERSION};
use crate::members::membership::Members;
use crate::node::node_state::announce_exit;
use crate::ports_sharing::server::PortServer;
use crate::ports_sharing::sites::serve_support::{fake_io, ip, site, Answer, Calls, SITE_IP};
use crate::ports_sharing::sites::{SitesTable, UsedSite};
use crate::ports_sharing::test_support::{node, tcp_echo};
use crate::ports_sharing::{Audience, PublishedPortsTable};
use crate::proxy::domains::DomainList;
use crate::proxy::front::NetDirectory;
use crate::proxy::open::{open_request, ClientKind};
use crate::proxy::path::{OpenRefused, OpenedUpstream};
use crate::proxy::route::RouteCtx;
use crate::proxy::serve::dispatch;
use crate::proxy::socks5::Target;
use crate::proxy::ProxyConfig;
use crate::site_checks::doh::Resolver;
use crate::site_checks::http_min::HttpLimits;
use crate::transport::net::facade::test_support::{pid, secret, Probe};
use crate::transport::net::mem::MemSyncNet;
use crate::transport::net::{
    BoxFuture, MemNet, NetStack, NetStackBuilder, PeerConn, ServiceHandler, StreamPair,
    SyncBackend, SyncCtx, EXIT, REPLICA_DOMAINS, REPLICA_NET,
};

/// A name the guest overrides to an address of its own: the direct path counts a connection to it.
pub(super) const STAND: &str = "stand.example";
/// A name the guest does not override: the direct path asks the resolver first, and the resolver counts.
pub(super) const PLAIN: &str = "plain.example";
/// The seeds of the nodes: the host of the names, the exit and the member that is neither.
pub(super) const HOST: u8 = 2;
const EXIT_SEED: u8 = 3;
const BYSTANDER: u8 = 4;
/// A refusal or a connection takes this long at most; the clock may be paused, so it is longer than a dial.
const LIMIT: Duration = Duration::from_secs(30);

/// A connection of a client lives this long; the test clock may be paused, so a hang still ends the test.
const SERVE_FOR: Duration = Duration::from_secs(3600);

/// What the host of the names does.
pub(super) enum Host {
    /// Shares both names on port 80; the lookup answers; the site is an echo on loopback.
    Real,
    /// Shares both names; the lookup fails.
    LookupFails,
    /// Shares no name.
    NoRecords,
    /// A member list without the host: it is offline for the guest.
    Offline,
    /// Any handler on the port service.
    Handler(Arc<dyn ServiceHandler>),
}

/// A stream counter that closes every stream at once.
pub(super) struct Counting(pub(super) Arc<AtomicUsize>);

impl ServiceHandler for Counting {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        let hits = self.0.clone();
        Box::pin(async move {
            while conn.accept().await.is_ok() {
                hits.fetch_add(1, Ordering::SeqCst);
            }
        })
    }
}

/// An exit that counts the streams, answers the request with OK and keeps what the client writes after it.
pub(super) struct Recording {
    hits: Arc<AtomicUsize>,
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl ServiceHandler for Recording {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        let (hits, bytes) = (self.hits.clone(), self.bytes.clone());
        Box::pin(async move {
            while let Ok(pair) = conn.accept().await {
                hits.fetch_add(1, Ordering::SeqCst);
                let bytes = bytes.clone();
                crate::node::output::spawn(record(pair, bytes));
            }
        })
    }
}

/// Answers the request of one stream with OK, then keeps its bytes until the end of the stream.
async fn record(mut pair: StreamPair, bytes: Arc<Mutex<Vec<u8>>>) -> Option<()> {
    let mut head = [0u8; 2];
    pair.recv.read_exact(&mut head).await.ok()?;
    let mut tail = vec![0u8; usize::from(head[1]) + 2];
    pair.recv.read_exact(&mut tail).await.ok()?;
    let ok = [EXIT_PROTOCOL_VERSION, EXIT_CODE_OK];
    pair.send.write_all(&ok).await.ok()?;
    let mut chunk = [0u8; 4096];
    loop {
        let n = pair.recv.read(&mut chunk).await.ok().filter(|n| *n > 0)?;
        bytes.lock().unwrap().extend_from_slice(&chunk[..n]);
    }
}

/// A loopback listener that counts the connections it accepts.
pub(super) struct Listener {
    pub(super) addr: SocketAddr,
    hits: Arc<AtomicUsize>,
}

impl Listener {
    async fn bind() -> Listener {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let count = hits.clone();
        crate::node::output::spawn(async move {
            while listener.accept().await.is_ok() {
                count.fetch_add(1, Ordering::SeqCst);
            }
        });
        Listener { addr, hits }
    }

    pub(super) fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

/// The ways a used name must never take.
pub(super) struct Others {
    pub(super) resolver: Listener,
    pub(super) direct: Listener,
    pub(super) exit: Arc<AtomicUsize>,
    pub(super) bystander: Arc<AtomicUsize>,
    /// What the client wrote to the exit after the request; set when the exit records (`Rig::start_recording`).
    pub(super) exit_bytes: Option<Arc<Mutex<Vec<u8>>>>,
}

impl Others {
    async fn new(recording: bool) -> Others {
        Others {
            resolver: Listener::bind().await,
            direct: Listener::bind().await,
            exit: Arc::default(),
            bystander: Arc::default(),
            exit_bytes: recording.then(Arc::default),
        }
    }

    /// The service of the exit: it counts, and it records when the rig asks.
    fn exit_service(&self) -> Arc<dyn ServiceHandler> {
        match &self.exit_bytes {
            Some(bytes) => Arc::new(Recording {
                hits: self.exit.clone(),
                bytes: bytes.clone(),
            }),
            None => Arc::new(Counting(self.exit.clone())),
        }
    }

    /// What the client wrote to the exit so far.
    pub(super) fn exit_written(&self) -> Vec<u8> {
        let bytes = self.exit_bytes.as_ref().expect("a recording exit");
        bytes.lock().unwrap().clone()
    }

    /// The four counts: resolver, direct path, exit, other member. It lets the tasks of the listeners run first.
    pub(super) async fn counts(&self) -> [usize; 4] {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let streams = |c: &Arc<AtomicUsize>| c.load(Ordering::SeqCst);
        let exit = streams(&self.exit);
        [
            self.resolver.hits(),
            self.direct.hits(),
            exit,
            streams(&self.bystander),
        ]
    }

    /// Fails when anything has left by one of the other ways.
    pub(super) async fn assert_untouched(&self) {
        let counts = self.counts().await;
        assert_eq!(counts, [0; 4], "resolver, direct path, exit, other member");
    }
}

/// One network of the guest: its configuration and what its host was asked.
pub(super) struct Built {
    pub(super) cfg: ProxyConfig,
    pub(super) calls: Calls,
    _keep: Box<dyn std::any::Any>,
}

/// The guest with one network `main`, and the counters.
pub(super) struct Rig {
    pub(super) nets: NetDirectory,
    pub(super) main: Built,
    pub(super) others: Others,
    echo: u16,
    extra: Vec<Built>,
}

impl Rig {
    pub(super) async fn start(host: Host) -> Rig {
        Rig::start_with(host, false).await
    }

    /// Like `start`, with an exit that answers OK and keeps what the client writes to it.
    pub(super) async fn start_recording(host: Host) -> Rig {
        Rig::start_with(host, true).await
    }

    async fn start_with(host: Host, recording: bool) -> Rig {
        let others = Others::new(recording).await;
        let echo = tcp_echo().await;
        let main = build(host, &others, echo).await;
        let nets = NetDirectory::default();
        nets.put(&NetSlotId::main(), main.cfg.clone());
        Rig {
            nets,
            main,
            others,
            echo,
            extra: Vec::new(),
        }
    }

    /// Another running network `id` with its own host; returns what that host is asked.
    pub(super) async fn add_net(&mut self, id: &NetSlotId, host: Host) -> Calls {
        let built = build(host, &self.others, self.echo).await;
        self.nets.put(id, built.cfg.clone());
        let calls = built.calls.clone();
        self.extra.push(built);
        calls
    }

    /// The guest uses `names` of the host in network `id`.
    pub(super) fn use_names(&self, id: &NetSlotId, names: &[&str]) {
        let node = pid(HOST);
        let list: Vec<UsedSite> = names
            .iter()
            .map(|name| UsedSite {
                name: name.to_string(),
                node,
            })
            .collect();
        self.nets.set_used_sites(id, &list);
    }

    /// A client connection that `dispatch` serves with the main network of the guest, as the proxy listener does;
    /// returns the client end.
    pub(super) async fn client(&self) -> TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
        let (client, accepted) = (client.unwrap(), accepted.unwrap().0);
        let (cfg, nets) = (self.main.cfg.clone(), self.nets.clone());
        let deadline = tokio::time::Instant::now() + SERVE_FOR;
        let from = client.local_addr().unwrap();
        crate::node::output::spawn(dispatch(accepted, Some(cfg), nets, from, deadline));
        client
    }

    /// `open_request` of the main network for `name:port`.
    pub(super) async fn open(
        &self,
        name: &str,
        port: u16,
        direct: bool,
    ) -> Result<OpenedUpstream, OpenRefused> {
        let target = Target::Domain(name.to_string());
        let opening = open_request(
            &self.main.cfg,
            &self.nets,
            &target,
            port,
            kind_of(direct),
            "test",
        );
        match tokio::time::timeout(LIMIT, opening).await {
            Ok(result) => result,
            Err(_) => panic!("open_request of {name} did not finish within {LIMIT:?}"),
        }
    }
}

async fn build(host: Host, others: &Others, echo: u16) -> Built {
    let net = MemNet::new();
    let calls = Calls::default();
    let online = !matches!(host, Host::Offline);
    let handler = host_handler(host, &calls, echo);
    let guest = node(&net, 1, Probe::new());
    let members = Members::default();
    let mut stacks = vec![node(&net, HOST, handler)];
    stacks.push(exit_stack(&net, others.exit_service()));
    stacks.push(node(
        &net,
        BYSTANDER,
        Arc::new(Counting(others.bystander.clone())),
    ));
    for (stack, seed) in stacks.iter().zip([HOST, EXIT_SEED, BYSTANDER]) {
        guest.add_hints(stack.invite_addrs()[0].clone());
        if online || seed != HOST {
            members.add_verified_conn(pid(seed));
        }
    }
    let (route, sync) = route_to_exit(members).await;
    Built {
        cfg: proxy_config(guest, route, others),
        calls,
        _keep: Box::new((net, stacks, sync)),
    }
}

fn host_handler(host: Host, calls: &Calls, echo: u16) -> Arc<dyn ServiceHandler> {
    let answer = Answer::Ips(vec![ip(SITE_IP)]);
    match host {
        Host::Handler(handler) => handler,
        Host::LookupFails => real_host(&[STAND, PLAIN], fake_io(calls, Answer::Error, echo)),
        Host::NoRecords => real_host(&[], fake_io(calls, answer, echo)),
        Host::Real | Host::Offline => real_host(&[STAND, PLAIN], fake_io(calls, answer, echo)),
    }
}

/// The port handler of a host that shares `names` on port 80 to everyone; the guest (seed 1) is a member.
fn real_host(names: &[&str], io: crate::ports_sharing::sites::SiteIo) -> Arc<dyn ServiceHandler> {
    let members = Members::default();
    members.add_verified_conn(pid(1));
    let sites = names
        .iter()
        .map(|n| site(n, &[80], Audience::All))
        .collect();
    let base = PortServer::base(
        members,
        PublishedPortsTable::new(vec![]),
        Default::default(),
    );
    Arc::new(PortServer {
        sites: SitesTable::new(sites),
        site_io: io,
        ..base
    })
}

/// An exit that runs `service`.
fn exit_stack(net: &MemNet, service: Arc<dyn ServiceHandler>) -> NetStack {
    NetStackBuilder::new(secret(EXIT_SEED))
        .transport(net.transport(&secret(EXIT_SEED)))
        .serve(EXIT, service)
        .build()
        .expect("the exit was built")
}

/// The route of the guest: the exit announces itself, so any name that takes the usual route goes to it.
async fn route_to_exit(members: Members) -> (RouteCtx, impl std::any::Any) {
    let sync = MemSyncNet::new();
    let ctx = SyncCtx {
        secret: secret(EXIT_SEED),
        network_seed: [9; 32],
        store_dir: None,
    };
    let backend = sync.backend(ctx);
    let shared = backend.open_replica(REPLICA_NET).await.unwrap();
    let own = backend.open_replica(REPLICA_DOMAINS).await.unwrap();
    announce_exit(shared.as_ref(), true).await.unwrap();
    let list = DomainList::open(shared, own).await.unwrap();
    let route = RouteCtx::new(members, list, pid(1), vec![pid(EXIT_SEED)]);
    (route, (sync, backend))
}

fn proxy_config(stack: NetStack, route: RouteCtx, others: &Others) -> ProxyConfig {
    let resolver = Resolver::new(
        others.resolver.addr,
        HttpLimits::default(),
        "meshtown-test".to_string(),
    );
    ProxyConfig {
        route,
        stack,
        pool: PeerConnPool::default(),
        resolver: Arc::new(resolver.expect("a resolver of the test")),
        host_overrides: Arc::new(HashMap::from([(STAND.to_string(), others.direct.addr)])),
        udp_slots: crate::proxy::udp_slots(),
        direct_iface: Default::default(),
        internal: Default::default(),
    }
}

/// The client kind of the test login: `direct` marks the direct login.
fn kind_of(direct: bool) -> ClientKind {
    match direct {
        true => ClientKind::Direct,
        false => ClientKind::Usual,
    }
}
