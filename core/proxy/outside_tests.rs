//! Tests of the policy of an outside client: every refusal has a test that fails without its branch.
//! The node is real, on loopback, with no exit, so a name that is not refused takes the direct route.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::{address_closed, closed_unless_own, is_inside, CLOSED_REASON};
use crate::config::config_file::NetSlotId;
use crate::exit::{PeerConnPool, UDPGW_HOST, UDPGW_PORT};
use crate::ports_sharing::sites::UsedSite;
use crate::ports_sharing::test_support::tcp_echo;
use crate::proxy::front::NetDirectory;
use crate::proxy::open::{open_request, ClientKind};
use crate::proxy::route::RouteCtx;
use crate::proxy::serve::{dispatch, ProxyConfig};
use crate::proxy::socks5::Target;
use crate::site_checks::doh::Resolver;
use crate::site_checks::http_min::HttpLimits;
use crate::transport::net::facade::test_support::{pid, within};

const WANT: &str = "refused: closed for outside clients";

/// A proxy config with a dead resolver, the given `host_overrides` and an empty exit list.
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

fn nets_of(cfg: &ProxyConfig) -> NetDirectory {
    let nets = NetDirectory::default();
    nets.put(&NetSlotId::main(), cfg.clone());
    nets
}

const MEMBER: ClientKind = ClientKind::OutsideMember;

/// The result text of a refusal, or a panic when the connection opened.
async fn refusal_of(cfg: &ProxyConfig, nets: &NetDirectory, target: Target, port: u16) -> String {
    refusal_for(ClientKind::Outside, (cfg, nets), target, port).await
}

/// `refusal_of` for a client of the given kind.
async fn refusal_for(
    kind: ClientKind,
    (cfg, nets): (&ProxyConfig, &NetDirectory),
    target: Target,
    port: u16,
) -> String {
    let opening = open_request(cfg, nets, &target, port, kind, "test");
    match within("the opening", opening).await {
        Ok(_) => panic!("{target}:{port} opened for an outside client ({kind:?})"),
        Err(refused) => {
            assert_eq!(refused.outcome.route_label, "outside", "{target}");
            refused.outcome.result
        }
    }
}

fn domain(name: &str) -> Target {
    Target::Domain(name.to_string())
}

#[tokio::test]
async fn outside_refuses_mesh_host() {
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    for name in ["node.meshtown", "meshtown", "a.b.meshtown"] {
        assert_eq!(refusal_of(&cfg, &nets, domain(name), 80).await, WANT);
    }
}

#[tokio::test]
async fn outside_refuses_used_site() {
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    let site = UsedSite {
        name: "site.example".to_string(),
        node: pid(2),
    };
    nets.set_used_sites(&NetSlotId::main(), &[site]);
    assert_eq!(
        refusal_of(&cfg, &nets, domain("site.example"), 80).await,
        WANT
    );
}

#[tokio::test]
async fn outside_refuses_loopback_ip_on_direct() {
    let echo = tcp_echo().await;
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    let ip = Target::Ip(IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(refusal_of(&cfg, &nets, ip.clone(), echo).await, WANT);
    // the same call as a usual client reaches the echo
    let usual = open_request(&cfg, &nets, &ip, echo, ClientKind::Usual, "test");
    assert!(within("the opening", usual).await.is_ok());
}

#[tokio::test]
async fn outside_refuses_private_name_after_lookup() {
    let echo = tcp_echo().await;
    let hosts = HashMap::from([
        (
            "local.example".to_string(),
            SocketAddr::from(([127, 0, 0, 1], echo)),
        ),
        (
            "lan.example".to_string(),
            SocketAddr::from(([10, 0, 0, 1], 80)),
        ),
    ]);
    let cfg = config(hosts).await;
    let nets = nets_of(&cfg);
    for name in ["local.example", "lan.example"] {
        assert_eq!(
            refusal_of(&cfg, &nets, domain(name), echo).await,
            WANT,
            "{name}"
        );
    }
    // a usual client reaches the same name
    let target = domain("local.example");
    let usual = open_request(&cfg, &nets, &target, echo, ClientKind::Usual, "test");
    assert!(within("the opening", usual).await.is_ok());
}

#[tokio::test]
async fn outside_refuses_gateway_target() {
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    // the address of the gateway is closed by the address check as well, so test the policy on its own
    assert!(is_inside(&nets, &domain(UDPGW_HOST), UDPGW_PORT));
    assert!(!is_inside(&nets, &domain(UDPGW_HOST), UDPGW_PORT + 1));
    let target = Target::Ip(UDPGW_HOST.parse().unwrap());
    assert_eq!(refusal_of(&cfg, &nets, target, UDPGW_PORT).await, WANT);
}

#[test]
fn outside_closes_own_and_closed_addresses() {
    assert!(address_closed("10.0.0.1".parse().unwrap()));
    assert!(address_closed("::1".parse().unwrap()));
    assert!(!address_closed("93.184.216.34".parse().unwrap()));
    assert!(CLOSED_REASON.contains("outside"));
}

#[tokio::test]
async fn outside_udp_route_refused() {
    let cfg = config(HashMap::new()).await;
    let refused = crate::proxy::path::open_udp_route_for(&cfg, ClientKind::Outside).await;
    assert_eq!(refused.err().expect("a refusal").outcome.result, WANT);
}

#[tokio::test]
async fn outside_udp_associate_refused() {
    associate_refused(b"\x05\x02\x00\x02\x01\x07outside\x01x").await;
}

/// An association request after the greeting `hello` gets "command not supported".
async fn associate_refused(hello: &[u8]) {
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (mut client, accepted) = (client.unwrap(), accepted.unwrap().0);
    let from = client.local_addr().unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    crate::node::output::spawn(dispatch(accepted, Some(cfg), nets, from, deadline));
    client.write_all(hello).await.unwrap();
    let mut greeting = [0u8; 4];
    within("the greeting", client.read_exact(&mut greeting))
        .await
        .unwrap();
    assert_eq!(greeting, [5, 2, 1, 0]);
    client
        .write_all(&[5, 3, 0, 1, 0, 0, 0, 0, 0, 0])
        .await
        .unwrap();
    let mut reply = [0u8; 10];
    within("the reply", client.read_exact(&mut reply))
        .await
        .unwrap();
    assert_eq!(reply[1], crate::proxy::socks5::REP_CMD_NOT_SUPPORTED);
}

#[test]
fn outside_closes_own_address_in_any_form() {
    let own = Ipv4Addr::new(93, 184, 216, 34);
    let probe = |ip: IpAddr| ip == IpAddr::V4(own);
    assert!(closed_unless_own(IpAddr::V4(own), probe));
    assert!(closed_unless_own(IpAddr::V6(own.to_ipv6_mapped()), probe));
    assert!(!closed_unless_own(IpAddr::V4(own), |_| false));
}

#[tokio::test]
async fn member_outside_reaches_mesh_names() {
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    for name in ["node.meshtown", "meshtown", "a.b.meshtown"] {
        let target = domain(name);
        let opening = open_request(&cfg, &nets, &target, 80, MEMBER, "test");
        assert!(within("the opening", opening).await.is_ok(), "{name}");
    }
}

#[tokio::test]
async fn member_outside_reaches_used_site() {
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    let site = UsedSite {
        name: "site.example".to_string(),
        node: pid(2),
    };
    nets.set_used_sites(&NetSlotId::main(), &[site]);
    let target = domain("site.example");
    let opening = open_request(&cfg, &nets, &target, 80, MEMBER, "test");
    // The host is not in the town, so the opening may fail; it must not fail with the outside refusal.
    if let Err(refused) = within("the opening", opening).await {
        assert_ne!(refused.outcome.result, WANT);
        assert_ne!(refused.outcome.route_label, "outside");
    }
}

#[tokio::test]
async fn member_outside_refuses_loopback_ip_on_direct() {
    let echo = tcp_echo().await;
    let cfg = config(HashMap::new()).await;
    let nets = nets_of(&cfg);
    let ip = Target::Ip(IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(refusal_for(MEMBER, (&cfg, &nets), ip, echo).await, WANT);
}

#[tokio::test]
async fn member_outside_refuses_private_name_after_lookup() {
    let echo = tcp_echo().await;
    let hosts = HashMap::from([
        (
            "local.example".to_string(),
            SocketAddr::from(([127, 0, 0, 1], echo)),
        ),
        (
            "lan.example".to_string(),
            SocketAddr::from(([10, 0, 0, 1], 80)),
        ),
    ]);
    let cfg = config(hosts).await;
    let nets = nets_of(&cfg);
    for name in ["local.example", "lan.example"] {
        let refusal = refusal_for(MEMBER, (&cfg, &nets), domain(name), echo).await;
        assert_eq!(refusal, WANT, "{name}");
    }
}

#[tokio::test]
async fn member_outside_refuses_gateway_target() {
    // The name maps to an open address, so only the gateway rule can refuse it before the connection.
    let open = SocketAddr::from(([93, 184, 216, 34], UDPGW_PORT));
    let cfg = config(HashMap::from([(UDPGW_HOST.to_string(), open)])).await;
    let nets = nets_of(&cfg);
    let refusal = refusal_for(MEMBER, (&cfg, &nets), domain(UDPGW_HOST), UDPGW_PORT).await;
    assert_eq!(refusal, WANT);
}

#[tokio::test]
async fn member_outside_udp_route_refused() {
    let cfg = config(HashMap::new()).await;
    let refused = crate::proxy::path::open_udp_route_for(&cfg, MEMBER).await;
    assert_eq!(refused.err().expect("a refusal").outcome.result, WANT);
}

#[tokio::test]
async fn member_outside_udp_associate_refused() {
    associate_refused(b"\x05\x02\x00\x02\x01\x0eoutside-member\x01x").await;
}

#[test]
fn the_outside_address_is_closed() {
    crate::transport::net::outside_addr::process().note(Some(Ipv4Addr::new(45, 67, 89, 10)));
    assert!(address_closed(IpAddr::from([45, 67, 89, 10])));
    assert!(!address_closed(IpAddr::from([45, 67, 89, 11])));
}
