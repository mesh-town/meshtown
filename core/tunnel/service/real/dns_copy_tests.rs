use super::*;

fn svc(name: &str, servers: &[&str]) -> ServiceDns {
    ServiceDns {
        service: name.into(),
        servers: servers.iter().map(|s| s.to_string()).collect(),
    }
}

fn services(list: Vec<ServiceDns>) -> DnsBackup {
    DnsBackup::Services(list)
}

#[test]
fn tunnel_address_is_dropped_from_the_copy() {
    let copy = services(vec![
        svc("Wi-Fi", &[TUN_GATEWAY, "1.1.1.1"]),
        svc("Ethernet", &[TUN_GATEWAY]),
    ]);
    let want = services(vec![svc("Wi-Fi", &["1.1.1.1"]), svc("Ethernet", &[])]);
    assert_eq!(without_tunnel(copy), want);
    assert_eq!(without_tunnel(DnsBackup::None), DnsBackup::None);
    let conf = DnsBackup::ResolvConf("nameserver 10.0.0.1\n".into());
    assert_eq!(without_tunnel(conf.clone()), conf);
}

#[test]
fn copy_without_tunnel_address_is_unchanged() {
    let copy = services(vec![svc("Wi-Fi", &["1.1.1.1", "8.8.8.8"]), svc("Eth", &[])]);
    assert_eq!(without_tunnel(copy.clone()), copy);
}

#[test]
fn copy_covers_services_outside_it_are_ignored() {
    let copy = services(vec![svc("Wi-Fi", &["1.1.1.1"])]);
    let now = services(vec![svc("Wi-Fi", &["1.1.1.1"]), svc("VPN", &["10.0.0.1"])]);
    assert!(covers(&copy, &now));
}

#[test]
fn copy_not_covered_when_a_service_differs_or_is_missing() {
    let copy = services(vec![svc("Wi-Fi", &["1.1.1.1"])]);
    assert!(!covers(&copy, &services(vec![svc("Wi-Fi", &["8.8.8.8"])])));
    assert!(!covers(&copy, &services(vec![svc("Eth", &["1.1.1.1"])])));
}

#[test]
fn other_kinds_are_compared_whole() {
    let a = DnsBackup::ResolvConf("a".into());
    assert!(covers(&a, &a.clone()));
    assert!(!covers(&a, &DnsBackup::ResolvConf("b".into())));
    assert!(covers(&DnsBackup::None, &DnsBackup::None));
    assert!(!covers(&DnsBackup::None, &services(vec![])));
}

#[test]
fn copy_not_covered_when_one_of_two_services_differs() {
    let copy = services(vec![svc("Wi-Fi", &["1.1.1.1"]), svc("Eth", &["8.8.8.8"])]);
    let differs = services(vec![svc("Wi-Fi", &["1.1.1.1"]), svc("Eth", &["9.9.9.9"])]);
    assert!(!covers(&copy, &differs));
    let missing = services(vec![svc("Wi-Fi", &["1.1.1.1"])]);
    assert!(!covers(&copy, &missing));
}
