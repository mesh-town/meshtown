use super::*;
use crate::node::identity::TemporaryReason;

fn pid(n: u8) -> PeerId {
    PeerId::from_bytes(&[n; 32]).unwrap()
}

#[test]
fn lines_hold_only_the_banner() {
    // given: a persistent identity, the name passed the check
    let id = pid(1);
    // when: the lines are built
    let lines = identity_lines(
        "abcd1234",
        id,
        "tree",
        Some(Ok("tree")),
        IdentityState::Persistent,
    );
    // then: only the banner
    let want = format!(
        "meshtown {}, network {} abcd1234, node {} \"tree\" ({}), identity persistent",
        env!("CARGO_PKG_VERSION"),
        crate::node::output::NET_NAME,
        id.fmt_short(),
        HEXLOWER.encode(id.as_bytes()),
    );
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0], want);
}

#[test]
fn bad_config_name_adds_second_line() {
    // given: the name from the config did not fit
    let lines = identity_lines(
        "abcd1234",
        pid(1),
        "tree",
        Some(Err("too long")),
        IdentityState::Persistent,
    );
    // then: the second line has the reason and the name taken
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[1],
        "name from the settings file (node.name) is not valid: too long; using name \"tree\" for this run"
    );
}

#[test]
fn temporary_identity_adds_its_text() {
    // given: a temporary identity
    let identity = IdentityState::Temporary(TemporaryReason::Declined);
    let lines = identity_lines("abcd1234", pid(1), "tree", None, identity);
    // then: the identity text follows the banner
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1], identity.warning_text().unwrap());
}

/// Whose addresses the file beside the settings holds.
#[cfg(feature = "net-hyper")]
enum CacheOf {
    ThisNetwork,
    OtherNetwork,
    Nobody,
}

/// Boots a `hyper` node against a silent bootstrap node; tells whether the announce had been made when
/// the start phase returned.
#[cfg(feature = "net-hyper")]
async fn announced_after_boot(file: CacheOf) -> Option<bool> {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mesh-boot-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let key = NetworkKey::generate().unwrap();
    let mut cfg = NodeConfig::for_loopback_test(key.clone());
    cfg.settings.net_choice.transports = vec!["hyper".into()];
    cfg.peers_cache_path = Some(dir.join("peers-cache.json"));
    write_cache(&cfg, &key, file);
    let mut opts = BindOpts::default();
    opts.hyper.bootstrap = Some(vec![silent.local_addr().unwrap().to_string()]);
    opts.announce_limit = Some(std::time::Duration::from_millis(100));
    let boot = tokio::time::timeout(
        std::time::Duration::from_secs(45),
        boot_endpoint_with(&cfg, opts),
    )
    .await
    .expect("boot did not finish in 45 s")
    .expect("boot");
    let hyper = boot.hyper.expect("typed hyper handle");
    let seen = hyper.net_info().net_seen;
    hyper.close().await;
    let _ = std::fs::remove_dir_all(&dir);
    seen
}

#[cfg(feature = "net-hyper")]
fn write_cache(cfg: &NodeConfig, key: &NetworkKey, file: CacheOf) {
    use crate::transport::net_mainline::unix_now;
    let id = match file {
        CacheOf::Nobody => return,
        CacheOf::ThisNetwork => key.subkeys().network_id_hex(),
        CacheOf::OtherNetwork => NetworkKey::from_bytes([5; 32]).subkeys().network_id_hex(),
    };
    let now = unix_now();
    let mut cache = PeersCache::load(cfg.peers_cache_path.as_deref(), &id, now);
    let peer = NodeSecret::from_bytes(&[2; 32]).peer_id();
    let at = crate::transport::net::AddrHint::Ip(([127, 0, 0, 1], 9).into());
    let entry = crate::transport::peers_cache::entry_for(None, peer, Some(&at), now);
    assert!(cache.remember(entry, now));
    cache.save().expect("save");
}

#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cache_of_this_network_lets_the_start_go_on() {
    assert_eq!(announced_after_boot(CacheOf::ThisNetwork).await, None);
}

#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cache_of_another_network_does_not_count() {
    assert_eq!(
        announced_after_boot(CacheOf::OtherNetwork).await,
        Some(true)
    );
}

#[cfg(feature = "net-hyper")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_cache_file_waits_for_the_announce() {
    assert_eq!(announced_after_boot(CacheOf::Nobody).await, Some(true));
}
