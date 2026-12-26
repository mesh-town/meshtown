use super::*;
use crate::members::network_key::NetworkKey;

async fn bind_transports(cfg: &NodeConfig, secret: &NodeSecret) -> Result<Bound> {
    bind_with(cfg, secret, &BindOpts::default()).await
}

fn cfg_with(names: &[&str], test_net: bool) -> NodeConfig {
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    cfg.settings.net_choice.transports = names.iter().map(|s| s.to_string()).collect();
    if !test_net {
        cfg.test_net = None;
    }
    cfg
}

fn secret() -> NodeSecret {
    crate::config::config_file::new_secret().unwrap()
}

/// Names are checked before bring-up: `hyper` without test_net passes the check.
#[test]
fn hyper_only_ok() {
    let names = vec!["hyper".to_string()];
    assert!(check_transport_names(&names, false).is_ok());
}

#[tokio::test]
async fn mem_without_test_net_refused() {
    let err = bind_transports(&cfg_with(&["mem"], false), &secret())
        .await
        .err()
        .expect("expected an error");
    assert!(err.to_string().contains("for tests only"), "{err}");
}

#[tokio::test]
async fn unknown_name_refused() {
    let err = bind_transports(&cfg_with(&["iroh"], true), &secret())
        .await
        .err()
        .expect("expected an error");
    assert!(
        err.to_string().contains("is not built; available: hyper"),
        "{err}"
    );
}

#[tokio::test]
async fn empty_list_refused() {
    let err = bind_transports(&cfg_with(&[], true), &secret())
        .await
        .err()
        .expect("expected an error");
    assert!(
        err.to_string().contains("the transport list is empty"),
        "{err}"
    );
}

#[tokio::test]
async fn mem_with_test_net_binds() {
    let list = bind_transports(&cfg_with(&["mem"], true), &secret())
        .await
        .unwrap()
        .list;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].kind(), "mem");
}

#[tokio::test]
async fn ephemeral_mem() {
    let net = MemNet::new();
    let t = bind_ephemeral(Some(&net)).await.unwrap();
    assert_eq!(t.kind(), "mem");
    t.close().await;
}

/// The one-off DHT (redeeming an invite) never reads or writes a table file.
#[cfg(feature = "net-hyper")]
#[test]
fn ephemeral_dht_has_no_table_file() {
    assert!(
        ephemeral_opts().table_file.is_none(),
        "a one-off DHT must not touch the saved table"
    );
}

/// The config's `dht_table_path` reaches the transport: closing it leaves the table file behind.
#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bind_with_passes_table_file_to_hyper() {
    // given: a config naming a table file, on a loopback DHT cluster
    let dir = scratch("bind-with");
    let file = dir.join("dht-nodes.txt");
    let cluster = crate::transport::net_hyper::test_cluster::cluster(3).await;
    let mut cfg = cfg_with(&["hyper"], true);
    cfg.dht_table_path = Some(file.clone());
    let opts = BindOpts {
        hyper: crate::transport::net_hyper::HyperOpts {
            bootstrap: Some(cluster.bootstrap()),
            ..Default::default()
        },
        ..Default::default()
    };
    // when: the transports are bound and the hyper one is closed
    let bound = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        bind_with(&cfg, &secret(), &opts),
    )
    .await
    .expect("bind did not finish in time")
    .expect("bind_with");
    bound.hyper.expect("typed hyper handle").close().await;
    // then: the file exists and holds at least one node address
    let text = std::fs::read_to_string(&file).expect("the table file is written on close");
    let nodes = text
        .lines()
        .filter(|l| l.parse::<std::net::SocketAddrV4>().is_ok());
    assert!(
        nodes.count() >= 1,
        "the file must list at least one node: {text:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The bootstrap address is a local UDP socket that never answers. The announce ends without a relay
/// accepting it, and the bind still succeeds: only a suspended DHT makes the announce fail.
#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bind_without_an_answering_bootstrap_still_comes_up() {
    // given: a silent UDP socket as the only bootstrap node
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let cfg = cfg_with(&["hyper"], true);
    let opts = BindOpts {
        hyper: crate::transport::net_hyper::HyperOpts {
            bootstrap: Some(vec![silent.local_addr().unwrap().to_string()]),
            ..Default::default()
        },
        ..Default::default()
    };
    // when: the transports are bound
    let began = std::time::Instant::now();
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(45),
        bind_with(&cfg, &secret(), &opts),
    )
    .await
    .expect("bind did not finish in 45 s");
    // then: the bind succeeds
    eprintln!("probe: bind took {:?}", began.elapsed());
    let bound = out.expect("bind must come up without an answering bootstrap");
    bound.hyper.expect("typed hyper handle").close().await;
}

/// A fresh temporary directory for one test.
#[cfg(feature = "net-hyper")]
fn scratch(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "mesh-start-transports-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("could not create the test's temporary directory");
    dir
}

#[cfg(feature = "net-hyper")]
#[test]
fn hyper_opts_carry_the_window_in_force() {
    use crate::node::machine_memory::{recv_window, set_recv_window_in_force};
    // given: the window in force is a fixed 256 KiB, and the caller's options carry another one
    let _window = crate::node::machine_memory::recv_window_test_lock();
    let mut opts = BindOpts::default();
    opts.hyper.recv_window = recv_window(768, 0, None);
    set_recv_window_in_force(Some(recv_window(256, 0, None)));

    // when: the transport options are built
    let built = hyper_opts(&opts, None);

    // then: the window in force wins over the caller's
    assert_eq!(built.recv_window, recv_window(256, 0, None));

    // given: the window in force is the rule with a 16 MiB budget, and the caller's options carry the default
    let budget = recv_window(0, 16, None);
    set_recv_window_in_force(Some(budget));
    let built = hyper_opts(&BindOpts::default(), None);

    // then: the default does not leak through
    assert_eq!(built.recv_window, budget);
    set_recv_window_in_force(None);
}

/// A stub whose `close` counts its calls and, with `hang`, never finishes.
#[cfg(feature = "net-hyper")]
struct CloseProbe {
    closes: std::sync::atomic::AtomicUsize,
    hang: bool,
}

#[cfg(feature = "net-hyper")]
impl Transport for CloseProbe {
    fn kind(&self) -> &'static str {
        "probe"
    }
    fn me(&self) -> crate::transport::net::PeerId {
        unimplemented!()
    }
    fn local_addr(&self) -> crate::transport::net::PeerAddr {
        unimplemented!()
    }
    fn can_reach(&self, _to: &crate::transport::net::PeerAddr) -> bool {
        unimplemented!()
    }
    fn add_hints(&self, _addr: &crate::transport::net::PeerAddr) {}
    fn set_relays(&self, _relays: &[crate::transport::net::RelayRef]) {}
    fn serve(&self, _svcs: &[crate::transport::net::ServiceId]) {}
    fn connect(
        &self,
        _to: &crate::transport::net::PeerAddr,
        _svc: crate::transport::net::ServiceId,
    ) -> crate::transport::net::BoxFuture<
        '_,
        crate::transport::net::NetResult<Arc<dyn crate::transport::net::PeerConn>>,
    > {
        unimplemented!()
    }
    fn accept(
        &self,
    ) -> crate::transport::net::BoxFuture<
        '_,
        Option<(
            crate::transport::net::ServiceId,
            Arc<dyn crate::transport::net::PeerConn>,
        )>,
    > {
        unimplemented!()
    }
    fn net_info(&self) -> crate::transport::net::NetInfo {
        unimplemented!()
    }
    fn close(&self) -> crate::transport::net::BoxFuture<'_, ()> {
        self.closes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let hang = self.hang;
        Box::pin(async move {
            if hang {
                std::future::pending::<()>().await;
            }
        })
    }
}

#[cfg(feature = "net-hyper")]
#[tokio::test(start_paused = true)]
async fn close_abandoned_closes_the_transport() {
    let probe = CloseProbe {
        closes: Default::default(),
        hang: false,
    };
    close_abandoned(&probe).await;
    assert_eq!(probe.closes.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[cfg(feature = "net-hyper")]
#[tokio::test(start_paused = true)]
async fn close_abandoned_gives_up_after_the_wait() {
    let probe = CloseProbe {
        closes: Default::default(),
        hang: true,
    };
    let start = tokio::time::Instant::now();
    close_abandoned(&probe).await;
    assert_eq!(start.elapsed(), ABANDONED_CLOSE_WAIT);
}

#[cfg(feature = "net-hyper")]
#[test]
fn ephemeral_opts_carry_the_window_in_force() {
    use crate::node::machine_memory::{recv_window, set_recv_window_in_force};
    // given: a fixed 256 KiB window in force
    let _window = crate::node::machine_memory::recv_window_test_lock();
    set_recv_window_in_force(Some(recv_window(256, 0, None)));

    // when: the options of the one-off DHT are built
    let built = ephemeral_opts();

    // then: they carry the window in force
    assert_eq!(built.recv_window, recv_window(256, 0, None));
    set_recv_window_in_force(None);
}

/// Binds `hyper` against a silent bootstrap node (its announce takes about 4 s) with the given limit; tells
/// whether the announce had been made when the bind returned.
#[cfg(feature = "net-hyper")]
async fn announced_after_bind(cached: bool, limit: Duration) -> Option<bool> {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let cfg = cfg_with(&["hyper"], true);
    let opts = BindOpts {
        hyper: crate::transport::net_hyper::HyperOpts {
            bootstrap: Some(vec![silent.local_addr().unwrap().to_string()]),
            ..Default::default()
        },
        cached,
        announce_limit: Some(limit),
    };
    let bound = tokio::time::timeout(Duration::from_secs(45), bind_with(&cfg, &secret(), &opts))
        .await
        .expect("bind did not finish in 45 s")
        .expect("bind_with");
    let hyper = bound.hyper.expect("typed hyper handle");
    let seen = hyper.net_info().net_seen;
    hyper.close().await;
    seen
}

#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn slow_announce_with_cache_starts_in_time() {
    let short = Duration::from_millis(100);
    assert_eq!(announced_after_bind(true, short).await, None);
}

#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn slow_announce_without_cache_waits_as_before() {
    let short = Duration::from_millis(100);
    assert_eq!(announced_after_bind(false, short).await, Some(true));
}

#[cfg(feature = "net-hyper")]
#[tokio::test(start_paused = true)]
async fn early_refusal_is_still_an_error() {
    let probe = CloseProbe {
        closes: Default::default(),
        hang: false,
    };
    let refused = Err(crate::transport::net::NetError::Closed);
    let err = settle_announce(&probe, refused).await.unwrap_err();
    assert!(err.is::<AnnounceFailed>(), "{err}");
    assert_eq!(probe.closes.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[cfg(feature = "net-hyper")]
#[tokio::test(start_paused = true)]
async fn pending_or_made_announce_keeps_the_transport() {
    let probe = CloseProbe {
        closes: Default::default(),
        hang: false,
    };
    settle_announce(&probe, Ok(true)).await.unwrap();
    let before = crate::node::output::log_summary(0).last_seq;
    settle_announce(&probe, Ok(false)).await.unwrap();
    let page = crate::node::output::log_page(before, usize::MAX);
    let said = "announce goes on in the background";
    assert!(page.lines.iter().any(|l| l.text == said));
    assert_eq!(probe.closes.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[cfg(feature = "net-hyper")]
#[test]
fn cached_start_waits_three_seconds() {
    let mut opts = BindOpts::default();
    assert_eq!(announce_limit(&opts), Duration::from_secs(3));
    opts.announce_limit = Some(Duration::from_millis(100));
    assert_eq!(announce_limit(&opts), Duration::from_millis(100));
}

/// The start waits for the limit of its options, not for the default one.
#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_limit_longer_than_the_announce_lets_it_finish() {
    let long = Duration::from_secs(40);
    assert_eq!(announced_after_bind(true, long).await, Some(true));
}
