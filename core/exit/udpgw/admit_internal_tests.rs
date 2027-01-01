//! The UDP gateway admits a literal address that the internal network list names, and refuses the others.

use super::super::LIMITS;
use super::*;
use crate::exit::udpgw::codec::{Frame, Target, FLAG_DATA};
use crate::exit::udpgw::test_support::cfg_with;
use crate::transport::net::facade::test_support::pid;
use std::collections::{HashMap, HashSet};

fn gateway_with_list(entries: &[&str]) -> Gateway {
    let cfg = cfg_with(HashMap::new());
    cfg.internal
        .set(&entries.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    Gateway {
        cfg,
        peer: pid(1),
        limits: LIMITS,
        replies: mpsc::channel(1).0,
        sessions: HashMap::new(),
        allowed: HashSet::new(),
        refused: HashSet::new(),
        pending: HashMap::new(),
        results: mpsc::channel(1).0,
        next_lookup: 0,
    }
}

#[tokio::test]
async fn listed_private_literal_is_admitted() {
    let mut gateway = gateway_with_list(&["10.20.0.0/16"]);
    let addr: SocketAddr = "10.20.1.1:9".parse().unwrap();
    assert!(gateway.admit(3, addr, false));
    assert!(!gateway.refused.contains(&3));
}

#[tokio::test]
async fn unlisted_private_literal_is_refused() {
    let mut gateway = gateway_with_list(&["10.20.0.0/16"]);
    let addr: SocketAddr = "10.30.1.1:9".parse().unwrap();
    assert!(!gateway.admit(3, addr, false));
    assert!(gateway.refused.contains(&3));
}

/// The address this host goes out from, when it is IPv4 (UDP `connect` sends no packets).
fn own_v4() -> Option<IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    Some(sock.local_addr().ok()?.ip()).filter(IpAddr::is_ipv4)
}

#[tokio::test]
async fn listed_own_address_is_still_refused() {
    let Some(own) = own_v4() else {
        eprintln!("no IPv4 route out - own-address probe skipped");
        return;
    };
    let mut gateway = gateway_with_list(&["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]);
    assert!(!gateway.admit(3, SocketAddr::new(own, 9), false));
    assert!(gateway.refused.contains(&3));
}

#[tokio::test]
async fn outside_address_is_refused_for_udp() {
    crate::transport::net::outside_addr::process()
        .note(Some(std::net::Ipv4Addr::new(45, 67, 89, 10)));
    let mut gateway = gateway_with_list(&[]);
    assert!(!gateway.admit(3, "45.67.89.10:9".parse().unwrap(), false));
    assert!(gateway.refused.contains(&3));
    assert!(gateway.admit(4, "45.67.89.11:9".parse().unwrap(), false));
}

#[tokio::test]
async fn allowed_targets_are_capped() {
    let mut gateway = gateway_with_list(&[]);
    let ip: IpAddr = "8.8.8.8".parse().unwrap();
    for port in 1..=4096 {
        assert!(gateway.admit(3, SocketAddr::new(ip, port), false));
    }
    assert_eq!(gateway.allowed.len(), 4096);
    for port in 4097..=5000 {
        assert!(gateway.admit(3, SocketAddr::new(ip, port), false));
    }
    assert_eq!(gateway.allowed.len(), 904);
}

#[tokio::test]
async fn a_mapped_literal_is_routed_as_ipv4() {
    let gateway = gateway_with_list(&[]);
    let mapped: SocketAddr = "[::ffff:8.8.8.8]:53".parse().unwrap();
    let plain: SocketAddr = "8.8.8.8:53".parse().unwrap();
    for target in [
        Target::Ip(mapped),
        Target::Domain("::ffff:8.8.8.8".into(), 53),
    ] {
        let frame = Frame {
            flags: FLAG_DATA,
            conn_id: 3,
            target: Some(target),
            data: Vec::new(),
        };
        let Route::Send(addr, false) = gateway.route(&frame) else {
            panic!("a literal address is sent at once");
        };
        assert_eq!(addr, plain);
    }
}
