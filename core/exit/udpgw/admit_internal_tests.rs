//! The UDP gateway admits a literal address that the internal network list names, and refuses the others.

use super::super::LIMITS;
use super::*;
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
