//! Tests for `proxy/path.rs`: a domain's address from the resolver cache without the network, and dropping the entry after
//! a failed direct connection. The resolver is "dead" (loopback port 1 is not listening): a live
//! DoH request would have failed, so success proves the answer was taken from the cache.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::exit::PeerConnPool;
use crate::iface_bind::test_support::loopback_name;
use crate::proxy::open::ClientKind;
use crate::proxy::path::bare::{open_bare, LABEL};
use crate::proxy::path::direct::address_of;
use crate::proxy::path::direct::open_direct_tcp;
use crate::proxy::path::*;
use crate::proxy::route::RouteCtx;
use crate::proxy::serve::ProxyConfig;
use crate::proxy::socks5::Target;
use crate::site_checks::doh::Resolver;
use crate::site_checks::http_min::HttpLimits;
use crate::transport::net_hyper::iface_hook::{set_out_iface, TEST_LOCK};

const DOMAIN: &str = "site.test";

/// A proxy config with a dead resolver and a `host_overrides` table; the node is real, on loopback.
async fn config(hosts: HashMap<String, SocketAddr>) -> ProxyConfig {
    let key = crate::members::network_key::NetworkKey::generate().unwrap();
    let node = crate::node::start_node(crate::node::NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    let resolver = Resolver::new(
        SocketAddr::from(([127, 0, 0, 1], 1)),
        HttpLimits::default(),
        "meshtown-test".to_string(),
    )
    .expect("resolver with a stub address");
    ProxyConfig {
        direct_iface: Default::default(),
        internal: Default::default(),
        route: RouteCtx::new(node.members.clone(), node.domains.clone(), node.id, vec![]),
        stack: node.stack.clone(),
        pool: PeerConnPool::default(),
        resolver: Arc::new(resolver),
        host_overrides: Arc::new(hosts),
        udp_slots: crate::proxy::udp_slots(),
    }
}

fn domain() -> Target {
    Target::Domain(DOMAIN.to_string())
}

mod address_of {
    use super::*;

    /// given a seeded cache and a dead resolver, when `address_of` a domain, then the address from the cache.
    #[tokio::test]
    async fn seeded_cache_answers_without_network() {
        let cfg = config(HashMap::new()).await;
        cfg.resolver
            .seed_cache_for_tests(DOMAIN, vec![Ipv4Addr::new(93, 184, 216, 34)]);

        let addr = address_of(&cfg, &domain(), 443)
            .await
            .expect("address from the cache without contacting DoH");

        assert_eq!(addr, SocketAddr::from(([93, 184, 216, 34], 443)));
    }

    /// given a cache with one closed address, when `address_of`, then the refusal "no usable address".
    #[tokio::test]
    async fn unusable_cached_address_is_filtered() {
        let cfg = config(HashMap::new()).await;
        cfg.resolver
            .seed_cache_for_tests(DOMAIN, vec![Ipv4Addr::new(127, 0, 0, 1)]);

        let e = address_of(&cfg, &domain(), 443).await.unwrap_err();

        assert!(e.to_string().contains("no usable address"), "{e:#}");
    }
}

mod direct {
    use super::*;

    /// given a cache entry and an address from `host_overrides` on a closed port, when the connection did not open,
    /// then the domain's cache entry is dropped.
    #[tokio::test]
    async fn failed_connect_forgets_cached_domain() {
        let dead = SocketAddr::from(([127, 0, 0, 1], 1));
        let cfg = config(HashMap::from([(DOMAIN.to_string(), dead)])).await;
        cfg.resolver
            .seed_cache_for_tests(DOMAIN, vec![Ipv4Addr::new(93, 184, 216, 34)]);
        assert!(cfg.resolver.cached_for_tests(DOMAIN).is_some());

        let refused = open_direct_tcp(&cfg, &domain(), 1, "test").await;

        assert!(refused.is_err(), "loopback port 1 is not listening");
        assert!(cfg.resolver.cached_for_tests(DOMAIN).is_none());
    }

    /// given an empty direct interface handle and a listening loopback server, when a direct connection opens, then it
    /// connects as before.
    #[tokio::test]
    async fn direct_path_empty_iface_connects_plain() {
        let server = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let addr = server.local_addr().unwrap();
        let cfg = config(HashMap::from([(DOMAIN.to_string(), addr)])).await;
        assert!(cfg.direct_iface.current().is_none());

        let opened = open_direct_tcp(&cfg, &domain(), addr.port(), "test").await;

        assert!(opened.is_ok(), "empty handle must connect plainly");
        assert!(server.accept().await.is_ok());
    }
}

mod tunnel_addresses {
    use super::*;

    const GATEWAY: [u8; 4] = [240, 0, 0, 1];
    const GATEWAY_PORT: u16 = 7300;
    const VIRTUAL: [u8; 4] = [198, 18, 0, 5];

    fn ip(octets: [u8; 4]) -> Target {
        Target::Ip(std::net::IpAddr::from(octets))
    }

    /// The refusal of an attempt and the time it took.
    async fn refusal_of(
        attempt: impl std::future::Future<Output = Result<OpenedUpstream, OpenRefused>>,
    ) -> (OpenRefused, Duration) {
        let started = Instant::now();
        let refused = attempt.await.err().expect("a refusal");
        (refused, started.elapsed())
    }

    #[tokio::test]
    async fn direct_route_refuses_the_gateway_after_a_pause() {
        let cfg = config(HashMap::new()).await;

        let target = ip(GATEWAY);

        let attempt = open_direct_tcp(&cfg, &target, GATEWAY_PORT, "test");
        let (refused, took) = refusal_of(attempt).await;

        assert!(took >= Duration::from_secs(1), "{took:?}");
        assert!(took < Duration::from_secs(3), "{took:?}");
        assert!(!refused.timed_out);
        assert_eq!(refused.outcome.route_label, "direct");
        assert_eq!(refused.outcome.result, "refused: UDP needs an exit");
    }

    #[tokio::test]
    async fn direct_route_refuses_a_virtual_address_at_once() {
        let cfg = config(HashMap::new()).await;
        cfg.direct_iface.set(Some(&loopback_name()));

        let target = ip(VIRTUAL);

        let attempt = open_direct_tcp(&cfg, &target, 443, "test");
        let (refused, took) = refusal_of(attempt).await;

        assert!(took < Duration::from_secs(1), "{took:?}");
        assert!(!refused.timed_out);
        assert_eq!(
            refused.outcome.result,
            "refused: address of the virtual network"
        );
    }

    #[tokio::test]
    async fn bare_route_refuses_the_gateway() {
        let client = (ClientKind::Usual, "test");

        let target = ip(GATEWAY);

        let attempt = open_bare(&target, GATEWAY_PORT, client);
        let (refused, took) = refusal_of(attempt).await;

        assert!(took >= Duration::from_secs(1), "{took:?}");
        assert!(took < Duration::from_secs(3), "{took:?}");
        assert_eq!(refused.outcome.route_label, LABEL);
        assert_eq!(refused.outcome.result, "refused: UDP needs an exit");
    }

    #[tokio::test]
    async fn bare_route_refuses_a_virtual_address_at_once() {
        let _turn = TEST_LOCK.lock().await;
        let target = ip(VIRTUAL);
        set_out_iface(Some(&loopback_name()));
        let attempt = open_bare(&target, 443, (ClientKind::Usual, "test"));
        let started = Instant::now();
        let opened = attempt.await;
        let took = started.elapsed();
        // The name is for the whole process: remove it before an assertion can panic.
        set_out_iface(None);

        let refused = opened.err().expect("a refusal");
        assert!(took < Duration::from_secs(1), "{took:?}");
        assert_eq!(refused.outcome.route_label, LABEL);
        assert_eq!(
            refused.outcome.result,
            "refused: address of the virtual network"
        );
    }
}

#[test]
fn no_answer_reason_names_busy_exit() {
    assert_eq!(no_answer_reason(true), "exit is busy (stream limit)");
    assert_eq!(no_answer_reason(false), "the selected exits did not answer");
}
