//! The gateway settings of the own direct path take the internal network list of the node.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;

use super::local_config;
use crate::exit::{InternalNet, PeerConnPool};
use crate::proxy::route::RouteCtx;
use crate::proxy::serve::ProxyConfig;
use crate::site_checks::doh::Resolver;
use crate::site_checks::http_min::HttpLimits;

async fn config_with(internal: InternalNet) -> ProxyConfig {
    let key = crate::members::network_key::NetworkKey::generate().unwrap();
    let node = crate::node::start_node(crate::node::NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    let resolver = Resolver::new(
        std::net::SocketAddr::from(([127, 0, 0, 1], 1)),
        HttpLimits::default(),
        "meshtown-test".to_string(),
    )
    .expect("resolver with a stub address");
    ProxyConfig {
        direct_iface: Default::default(),
        internal,
        route: RouteCtx::new(node.members.clone(), node.domains.clone(), node.id, vec![]),
        stack: node.stack.clone(),
        pool: PeerConnPool::default(),
        resolver: Arc::new(resolver),
        host_overrides: Arc::new(HashMap::new()),
        udp_slots: crate::proxy::udp_slots(),
    }
}

#[tokio::test]
async fn local_config_takes_node_internal_list() {
    let internal = InternalNet::default();
    internal.set(&["10.20.0.0/16".to_string()]);
    let cfg = config_with(internal).await;
    let list = local_config(&cfg).internal.current();
    assert!(list.lifts("10.20.1.1".parse::<IpAddr>().unwrap()));
    assert!(!list.lifts("10.30.1.1".parse::<IpAddr>().unwrap()));
}

#[tokio::test]
async fn local_config_sees_live_list_change() {
    let internal = InternalNet::default();
    let cfg = config_with(internal.clone()).await;
    assert!(!local_config(&cfg)
        .internal
        .current()
        .matches_name("a.corp.example"));
    internal.set(&["*.corp.example".to_string()]);
    assert!(local_config(&cfg)
        .internal
        .current()
        .matches_name("a.corp.example"));
}
