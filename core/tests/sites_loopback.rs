//! Integration test for shared sites: two real nodes on loopback. A shares a site name, B reads the
//! entry from the shared document, and the scan that an older node does for ports does not see it.
//!
//! What it does: checks that the entry reaches a member and that removing the site removes the entry.
//! What it does not do: it does not open a connection to the site.
//! Links: `meshtown_core::ports_sharing::sites`; the pair harness is `core/tests/common/socks_pair.rs`.

#[path = "common/socks_pair.rs"]
mod common;

use std::time::Duration;

use meshtown_core::members::network_key::NetworkKey;
use meshtown_core::node::{self, NodeConfig, RunningNode};
use meshtown_core::ports_sharing::{Audience, Proto, Published, Site, SitesDoc};
use tokio::time::{sleep, Instant};

use common::{introduce, wait_member};

/// A publishes the TCP port 8080, B publishes nothing; both know each other.
async fn pair_with_a_port() -> (RunningNode, RunningNode) {
    let key = NetworkKey::generate().unwrap();
    let mut cfg_a = NodeConfig::for_loopback_test(key.clone());
    cfg_a.settings.exit_enabled = false;
    cfg_a.settings.ports_published = vec![Published {
        proto: Proto::Tcp,
        port: 8080,
        name: "svc".to_string(),
        audience: Audience::All,
    }];
    let mut cfg_b = NodeConfig::for_loopback_test(key);
    cfg_b.settings.exit_enabled = false;
    let a = node::start_node(cfg_a).await.unwrap();
    let b = node::start_node(cfg_b).await.unwrap();
    introduce(&a, &b).await;
    wait_member(&a, b.id, Duration::from_secs(20)).await;
    wait_member(&b, a.id, Duration::from_secs(20)).await;
    (a, b)
}

/// Waits until `cond` becomes true, no longer than `limit`.
async fn wait_for<F, Fut>(limit: Duration, what: &str, mut cond: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if cond().await {
            return;
        }
        sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out after {limit:?}: {what}");
}

/// The ports of `a` that `b` sees with the scan of port entries, sorted.
async fn seen_ports(b: &RunningNode, a: &RunningNode) -> Vec<(Proto, u16)> {
    let views = b.ports_doc.read_all().await.unwrap_or_default();
    let mut v: Vec<_> = views
        .into_iter()
        .filter(|p| p.author == a.id && p.record.is_some())
        .map(|p| (p.proto, p.port))
        .collect();
    v.sort_unstable();
    v
}

fn stand() -> Site {
    Site {
        name: "stand.corp.example".to_string(),
        ports: vec![443, 8443],
        audience: Audience::All,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn record_reaches_member_and_old_prefix_scan_ignores_it() {
    // given: A shares a port, and B and A are members of one network
    let (a, b) = pair_with_a_port().await;
    let doc_b = SitesDoc::new(b.domains.shared_replica());
    // when: A shares a site while it runs
    a.set_ports_sites(vec![stand()]);
    // then: B reads the site entry with its ports
    wait_for(
        Duration::from_secs(10),
        "the site entry reaches B",
        || async {
            let views = doc_b.read_all().await.unwrap_or_default();
            views.iter().any(|v| {
                v.author == a.id
                    && v.name == "stand.corp.example"
                    && v.record.as_ref().is_some_and(|r| r.ports == [443, 8443])
            })
        },
    )
    .await;
    // and: the scan for ports sees the port only
    assert_eq!(seen_ports(&b, &a).await, [(Proto::Tcp, 8080)]);
    // when: A stops sharing the site
    a.set_ports_sites(vec![]);
    // then: the entry leaves B's view, and the port stays
    wait_for(
        Duration::from_secs(10),
        "the site entry is removed",
        || async { doc_b.read_all().await.unwrap_or_default().is_empty() },
    )
    .await;
    assert_eq!(seen_ports(&b, &a).await, [(Proto::Tcp, 8080)]);
    a.shutdown().await;
    b.shutdown().await;
}
