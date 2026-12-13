use super::*;

/// The gateway of the tunnel on Linux; the tests pass it, so they run on every system.
const GW: &str = "192.0.2.34";
/// The gateway of the versions before the change: with a live hold device it is a real router.
const OLD: &str = "10.0.0.1";

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

#[test]
fn parses_nameserver_lines() {
    let text = "# comment\n; other\nnameserver 192.0.2.1\n  nameserver   2001:db8::1  \n\
        nameserver 192.0.2.2 # tail\nnameserver foo\nnameserver\nsearch lan\n\
        nameserver fe80::1%eth0\nnameservers 192.0.2.9\n";
    assert_eq!(
        parse_nameservers(text),
        [
            ip("192.0.2.1"),
            ip("2001:db8::1"),
            ip("192.0.2.2"),
            ip("fe80::1")
        ]
    );
}

#[test]
fn merge_joins_files_without_repeats() {
    let a = Some("nameserver 127.0.0.53\n".to_string());
    let b = Some("nameserver 192.0.2.1\nnameserver 127.0.0.53\n".to_string());
    assert_eq!(
        merge(&[a, None, b], true, GW),
        Some(vec![ip("127.0.0.53"), ip("192.0.2.1")])
    );
}

#[test]
fn merge_without_servers_is_unknown() {
    assert_eq!(merge(&[None, None], true, GW), None);
    assert_eq!(merge(&[Some("search lan\n".to_string())], true, GW), None);
}

#[test]
fn trailing_comment_without_space_is_dropped() {
    let text = "nameserver 192.0.2.3#tail\nnameserver 192.0.2.4;tail\n";
    assert_eq!(parse_nameservers(text), [ip("192.0.2.3"), ip("192.0.2.4")]);
}

#[test]
fn tunnel_gateway_is_dropped() {
    let text = Some("# tun2proxy\nnameserver 192.0.2.34\n".to_string());
    assert_eq!(merge(&[text], true, GW), None);
    let both = Some("nameserver 192.0.2.34\n".to_string());
    let other = Some("nameserver 192.0.2.1\n".to_string());
    assert_eq!(merge(&[both, other], true, GW), Some(vec![ip("192.0.2.1")]));
}

#[test]
fn router_only_file_counts_while_tunnel_down() {
    let text = Some("nameserver 192.0.2.34\n".to_string());
    assert_eq!(merge(&[text], false, GW), Some(vec![ip("192.0.2.34")]));
}

#[test]
fn old_gateway_is_a_router_while_hold_device_lives() {
    let old = Some("nameserver 10.0.0.1\n".to_string());
    assert_eq!(merge(&[old], true, GW), Some(vec![ip(OLD)]));
    let new = Some("nameserver 192.0.2.34\n".to_string());
    assert_eq!(merge(&[new], true, GW), None);
}

#[test]
fn router_at_tunnel_address_stays() {
    let text = Some("nameserver 10.0.0.1\nnameserver 192.0.2.1\n".to_string());
    assert_eq!(
        merge(&[text], true, GW),
        Some(vec![ip("10.0.0.1"), ip("192.0.2.1")])
    );
}

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

fn saved(text: &str) -> Option<DnsBackup> {
    Some(DnsBackup::ResolvConf(text.to_string()))
}

#[test]
fn saved_copy_fills_servers_under_the_mount() {
    let t = [
        some("nameserver 192.0.2.34\n"),
        some("nameserver 192.0.2.34\n"),
    ];
    let got = servers_with(&t, saved("nameserver 192.0.2.53\n"), true, GW);
    assert_eq!(got, Some(vec![ip("192.0.2.53")]));
}

#[test]
fn no_saved_copy_keeps_none() {
    let t = [
        some("nameserver 192.0.2.34\n"),
        some("nameserver 192.0.2.34\n"),
    ];
    assert_eq!(servers_with(&t, None, true, GW), None);
}

#[test]
fn saved_copy_adds_to_system_servers() {
    let t = [some("nameserver 1.1.1.1\n")];
    let got = servers_with(&t, saved("nameserver 192.0.2.53\n"), true, GW);
    assert_eq!(got, Some(vec![ip("1.1.1.1"), ip("192.0.2.53")]));
}

#[test]
fn saved_copy_of_router_counts() {
    let t = [some("# tun2proxy\nnameserver 192.0.2.34\n")];
    let got = servers_with(&t, saved("nameserver 10.0.0.1\n"), true, GW);
    assert_eq!(got, Some(vec![ip("10.0.0.1")]));
}

#[cfg(unix)]
#[test]
fn read_servers_in_takes_the_saved_copy() {
    use crate::tunnel::service::real::unix_files::{write_file, DNS_FILE};
    let dir = std::env::temp_dir().join(format!("mt-resolvers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let conf = dir.join("resolv.conf");
    std::fs::write(&conf, "nameserver 192.0.2.34\n").unwrap();
    let dns = dir.join(DNS_FILE);
    let copy = DnsBackup::ResolvConf("nameserver 192.0.2.53\n".into());
    write_file(&dns, &copy).unwrap();
    let files = [conf.as_path(), conf.as_path()];
    let net = dir.join("net");
    std::fs::create_dir_all(net.join(super::super::HOLD_TUN)).unwrap();
    let no_net = dir.join("no-net");
    assert_eq!(
        read_servers_in(&files, &dns, &net, GW),
        Some(vec![ip("192.0.2.53")])
    );
    std::fs::remove_file(&dns).unwrap();
    assert_eq!(read_servers_in(&files, &dns, &net, GW), None);
    assert_eq!(
        read_servers_in(&files, &dns, &no_net, GW),
        Some(vec![ip("192.0.2.34")])
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn read_servers_in_sees_hold_device() {
    // given: a file with only the gateway, no saved copy, a fake /sys/class/net
    let dir = std::env::temp_dir().join(format!("mt-resolvers-dev-{}", std::process::id()));
    let net = dir.join("net");
    std::fs::create_dir_all(&net).unwrap();
    let conf = dir.join("resolv.conf");
    std::fs::write(&conf, "nameserver 192.0.2.34\n").unwrap();
    let dns = dir.join("dns");
    let files = [conf.as_path()];
    // when/then: no hold device, so the gateway may be a router
    assert_eq!(
        read_servers_in(&files, &dns, &net, GW),
        Some(vec![ip("192.0.2.34")])
    );
    // when/then: the hold device is present, so the file is the file of the tunnel
    std::fs::create_dir(net.join(super::super::HOLD_TUN)).unwrap();
    assert_eq!(read_servers_in(&files, &dns, &net, GW), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn read_servers_in_keeps_old_gateway_router_with_hold_device() {
    // given: the hold device lives and the file names 10.0.0.1, which a home router owns
    let dir = std::env::temp_dir().join(format!("mt-resolvers-old-{}", std::process::id()));
    let net = dir.join("net");
    std::fs::create_dir_all(net.join(super::super::HOLD_TUN)).unwrap();
    let conf = dir.join("resolv.conf");
    std::fs::write(&conf, "nameserver 10.0.0.1\n").unwrap();
    let files = [conf.as_path()];
    // when/then: the server is kept, so the wall lets its lookups out
    assert_eq!(
        read_servers_in(&files, &dir.join("dns"), &net, GW),
        Some(vec![ip("10.0.0.1")])
    );
    // when/then: the file of the new tunnel gives no server
    std::fs::write(&conf, "nameserver 192.0.2.34\n").unwrap();
    assert_eq!(read_servers_in(&files, &dir.join("dns"), &net, GW), None);
    std::fs::remove_dir_all(&dir).unwrap();
}
