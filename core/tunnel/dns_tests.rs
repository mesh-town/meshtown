use super::dns::{
    entry_acceptable, parse_servers, parse_services, points_at_tunnel, put_then_restart,
    resolved_owns, restart_due,
};
use super::state::ServiceDns;
use std::cell::RefCell;
use std::path::Path;
use std::time::{Duration, Instant};

#[test]
fn restart_follows_copy_whatever_it_gives() {
    for fail in [true, false] {
        let log = RefCell::new(Vec::new());
        let done = put_then_restart(
            || {
                log.borrow_mut().push("put");
                if fail {
                    Err(std::io::Error::other("x"))
                } else {
                    Ok(())
                }
            },
            || log.borrow_mut().push("restart"),
        );
        assert_eq!(*log.borrow(), ["put", "restart"]);
        assert_eq!(done.is_err(), fail);
    }
}

#[test]
fn restart_waits_for_the_gap() {
    let now = Instant::now() + Duration::from_secs(60);
    assert!(restart_due(None, now));
    assert!(!restart_due(Some(now - Duration::from_secs(14)), now));
    assert!(restart_due(Some(now - Duration::from_secs(15)), now));
}

#[test]
fn services_skip_the_note_and_disabled_ones() {
    let text = "An asterisk (*) denotes that a network service is disabled.\nWi-Fi\n*Thunderbolt Bridge\nUSB 10/100/1000 LAN\n";
    assert_eq!(parse_services(text), ["Wi-Fi", "USB 10/100/1000 LAN"]);
}

#[test]
fn servers_are_addresses_only() {
    assert_eq!(
        parse_servers("1.1.1.1\n2606:4700:4700::1111\n"),
        ["1.1.1.1", "2606:4700:4700::1111"]
    );
    assert!(parse_servers("There aren't any DNS Servers set on Wi-Fi.\n").is_empty());
}

#[test]
fn resolver_pointing_at_the_tunnel_is_recognized() {
    assert!(points_at_tunnel("# generated\nnameserver 10.0.0.1\n"));
    assert!(!points_at_tunnel("nameserver 192.168.1.1\n"));
}

fn entry(service: &str, servers: &[&str]) -> ServiceDns {
    ServiceDns {
        service: service.into(),
        servers: servers.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn restore_refuses_bad_entries() {
    assert!(entry_acceptable(&entry("Wi-Fi", &["1.1.1.1", "::1"])));
    assert!(
        entry_acceptable(&entry("Wi-Fi", &[])),
        "no servers means automatic"
    );
    assert!(
        !entry_acceptable(&entry("-setdnsservers", &["1.1.1.1"])),
        "a name that looks like an option"
    );
    assert!(!entry_acceptable(&entry("", &[])));
    assert!(
        !entry_acceptable(&entry("Wi-Fi", &["1.1.1.1", "evil.example"])),
        "a server that is not an address"
    );
}

#[test]
fn resolved_file_is_owned() {
    assert!(resolved_owns(Path::new("/run/systemd/resolve/resolv.conf")));
    assert!(resolved_owns(Path::new(
        "/run/systemd/resolve/stub-resolv.conf"
    )));
}

#[test]
fn static_file_is_not_owned() {
    assert!(!resolved_owns(Path::new("/etc/resolv.conf")));
    assert!(!resolved_owns(Path::new("/usr/lib/systemd/resolv.conf")));
    assert!(!resolved_owns(Path::new("/run/systemd/resolved.conf")));
}
