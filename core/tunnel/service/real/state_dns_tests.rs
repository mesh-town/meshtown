use std::cell::Cell;

use super::*;

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn plan_keeps_foreign_servers() {
    assert_eq!(plan(&v(&["192.168.1.1"]), &v(&["192.0.2.1"])), Heal::Keep);
}

#[test]
fn plan_sets_lease_servers() {
    let got = plan(&v(&["10.0.0.1"]), &v(&["192.0.2.1"]));
    assert_eq!(got, Heal::Set(v(&["192.0.2.1"])));
}

#[test]
fn plan_removes_without_lease() {
    assert_eq!(plan(&v(&["10.0.0.1"]), &[]), Heal::Remove);
}

#[test]
fn plan_drops_gateway_from_lease() {
    assert_eq!(plan(&v(&["10.0.0.1"]), &v(&["10.0.0.1"])), Heal::Remove);
}

#[test]
fn parses_list_output() {
    let text = "  subKey [0] = State:/Network/Service/ADF8FA63-9644-40DF-BCD7-6ACC4F3EAE36/DNS\n  subKey [1] = State:/Network/Service/x;y/DNS\n  subKey [2] = State:/Other/DNS\n";
    let want = v(&["State:/Network/Service/ADF8FA63-9644-40DF-BCD7-6ACC4F3EAE36/DNS"]);
    assert_eq!(parse_keys(text), want);
}

#[test]
fn parses_show_dns_output() {
    let text = "<dictionary> {\n  ServerAddresses : <array> {\n    0 : 10.0.0.1\n    1 : 192.0.2.7\n  }\n}\n";
    assert_eq!(parse_servers(text), v(&["10.0.0.1", "192.0.2.7"]));
}

#[test]
fn parses_show_ipv4_output() {
    let text = "<dictionary> {\n  Addresses : <array> {\n    0 : 192.0.2.5\n  }\n  InterfaceName : en0\n}\n";
    assert_eq!(parse_iface(text), Some("en0".to_string()));
    assert_eq!(parse_iface("  InterfaceName : en0;x\n"), None);
}

#[test]
fn parses_getpacket_output() {
    let text = "options:\nsubnet_mask (ip): 255.255.255.0\ndomain_name_server (ip_mult): {192.0.2.1, 192.0.2.2}\nlease_time (uint32): 0x1c20\n";
    assert_eq!(parse_lease(text), v(&["192.0.2.1", "192.0.2.2"]));
    assert!(parse_lease("options:\n").is_empty());
}

#[test]
fn stale_start_heals_without_file() {
    let (healed, stale) = (Cell::new(0), Cell::new(0));
    let heal = || {
        healed.set(healed.get() + 1);
        Ok(())
    };
    stale_start(false, &AtomicBool::new(false), heal, || stale.set(1));
    assert_eq!((healed.get(), stale.get()), (1, 0));
}

#[test]
fn stale_start_skips_heal_after_tunnel_started() {
    let healed = Cell::new(false);
    let heal = || {
        healed.set(true);
        Ok(())
    };
    stale_start(false, &AtomicBool::new(true), heal, || {});
    assert!(!healed.get());
}
