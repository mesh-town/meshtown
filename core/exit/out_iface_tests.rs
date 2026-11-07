//! The interface an exit connection is bound to: `exit.interface` first, then the tunnel's.

use crate::exit::test_support::exit_config;
use std::collections::HashMap;

#[test]
fn exit_uses_tunnel_iface_when_unset() {
    let cfg = exit_config(HashMap::new());
    assert!(cfg.out_iface().is_none());
    cfg.tunnel_iface.set(Some("en0"));
    assert_eq!(cfg.out_iface().as_deref(), Some("en0"));
}

#[test]
fn exit_interface_wins_over_tunnel() {
    let cfg = exit_config(HashMap::new());
    cfg.tunnel_iface.set(Some("en0"));
    cfg.iface.set(Some("eth1"));
    assert_eq!(cfg.out_iface().as_deref(), Some("eth1"));
}
